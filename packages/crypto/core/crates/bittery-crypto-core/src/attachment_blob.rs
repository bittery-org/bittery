//! The content of an Attachment, sealed in pieces, so that a file of any size needs little memory and nobody
//! gets a byte of it that was not checked.
//!
//! ```text
//! "BITFILE1" | salt (32) | piece | piece | … | last piece
//! ```
//!
//! Each piece is AES-256-GCM over 64 KiB of the file, and the last one over what is left. The key is made with
//! HKDF-SHA256 out of the Attachment key, the salt and what the file is bound to. It seals this one content, so
//! the nonce only counts the pieces, and its last byte says which one ends the file. Pieces cannot be exchanged,
//! left out or added. This is how age seals its files, with another cipher.

use aes_gcm::{
    aead::{AeadInOut, KeyInit},
    Aes256Gcm, Tag,
};
use hkdf::Hkdf;
use rand::Rng;
use sha2::Sha256;
use thiserror::Error;
use zeroize::Zeroizing;

use crate::key_rotation::joined;
use crate::system_rng;

const NAME: &[u8; 8] = b"BITFILE1";
const SALT_BYTES: usize = 32;
const HEADER_BYTES: usize = NAME.len() + SALT_BYTES;
const PIECE_BYTES: usize = 64 * 1024;
const TAG_BYTES: usize = 16;
const CONTENT_KEY_LABEL: &[u8] = b"bittery-attachment-content-v1";

#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum AttachmentBlobError {
    #[error("this is no sealed attachment")]
    Invalid,
    #[error("the attachment was changed, or belongs somewhere else")]
    NotAuthentic,
}

/// How long the content of a file is once it is sealed.
pub fn sealed_attachment_length(file_length: u64) -> Option<u64> {
    let pieces = file_length.div_ceil(PIECE_BYTES as u64).max(1);
    pieces
        .checked_mul(TAG_BYTES as u64)?
        .checked_add(HEADER_BYTES as u64)?
        .checked_add(file_length)
}

/// What the content belongs to: the Vault of the upload, the Attachment, and who uploaded it.
pub struct AttachmentBlobScope {
    vault_id: String,
    attachment_id: String,
    user_id: String,
}

impl AttachmentBlobScope {
    pub fn new(vault_id: String, attachment_id: String, user_id: String) -> Self {
        Self {
            vault_id,
            attachment_id,
            user_id,
        }
    }
}

/// The pieces of one content, in their order.
struct Pieces {
    cipher: Aes256Gcm,
    next: u64,
}

impl Pieces {
    fn new(
        attachment_key: &[u8; 32],
        salt: &[u8],
        scope: &AttachmentBlobScope,
    ) -> Result<Self, AttachmentBlobError> {
        let info = joined(&[
            CONTENT_KEY_LABEL,
            scope.vault_id.as_bytes(),
            scope.attachment_id.as_bytes(),
            scope.user_id.as_bytes(),
        ]);
        let info = info.map_err(|_| AttachmentBlobError::Invalid)?;
        let mut key = Zeroizing::new([0; 32]);
        Hkdf::<Sha256>::new(Some(salt), attachment_key)
            .expand(&info, key.as_mut())
            .map_err(|_| AttachmentBlobError::Invalid)?;
        Ok(Self {
            cipher: Aes256Gcm::new(&(*key).into()),
            next: 0,
        })
    }

    fn nonce(&mut self, is_last: bool) -> [u8; 12] {
        let mut nonce = [0; 12];
        nonce[3..11].copy_from_slice(&self.next.to_be_bytes());
        nonce[11] = u8::from(is_last);
        self.next += 1;
        nonce
    }

    fn seal(&mut self, piece: &[u8], is_last: bool, into: &mut Vec<u8>) {
        let nonce = self.nonce(is_last);
        let start = into.len();
        into.extend_from_slice(piece);
        let sealed = &mut into[start..];
        let tag = self
            .cipher
            .encrypt_inout_detached(&nonce.into(), &[], sealed.into())
            .expect("a piece is far below the limit of GCM");
        into.extend_from_slice(&tag);
    }

    fn open(
        &mut self,
        sealed: &[u8],
        is_last: bool,
        into: &mut Vec<u8>,
    ) -> Result<(), AttachmentBlobError> {
        let length = sealed.len().checked_sub(TAG_BYTES);
        let length = length.ok_or(AttachmentBlobError::Invalid)?;
        // Only an empty file has an empty piece. So each file has one sealed length.
        if length == 0 && self.next > 0 {
            return Err(AttachmentBlobError::Invalid);
        }
        let (content, tag) = sealed.split_at(length);
        let tag = Tag::try_from(tag).map_err(|_| AttachmentBlobError::Invalid)?;
        let nonce = self.nonce(is_last);
        let mut piece = Zeroizing::new(content.to_vec());
        self.cipher
            .decrypt_inout_detached(&nonce.into(), &[], piece.as_mut_slice().into(), &tag)
            .map_err(|_| AttachmentBlobError::NotAuthentic)?;
        into.extend_from_slice(&piece);
        Ok(())
    }
}

pub struct AttachmentBlobEncryptor {
    pieces: Pieces,
    header: Option<[u8; HEADER_BYTES]>,
    /// Less than a piece, or a whole one that may be the last.
    waiting: Zeroizing<Vec<u8>>,
}

impl AttachmentBlobEncryptor {
    pub fn new(
        attachment_key: &[u8; 32],
        scope: &AttachmentBlobScope,
    ) -> Result<Self, AttachmentBlobError> {
        let mut salt = [0; SALT_BYTES];
        system_rng().fill_bytes(&mut salt);
        Self::with_salt(attachment_key, scope, salt)
    }

    fn with_salt(
        attachment_key: &[u8; 32],
        scope: &AttachmentBlobScope,
        salt: [u8; SALT_BYTES],
    ) -> Result<Self, AttachmentBlobError> {
        let mut header = [0; HEADER_BYTES];
        header[..NAME.len()].copy_from_slice(NAME);
        header[NAME.len()..].copy_from_slice(&salt);
        Ok(Self {
            pieces: Pieces::new(attachment_key, &salt, scope)?,
            header: Some(header),
            waiting: Zeroizing::new(Vec::with_capacity(PIECE_BYTES)),
        })
    }

    pub fn push(&mut self, mut file: &[u8]) -> Vec<u8> {
        let mut sealed = Vec::with_capacity(HEADER_BYTES + file.len() + PIECE_BYTES + TAG_BYTES);
        sealed.extend(self.header.take().into_iter().flatten());
        while !file.is_empty() {
            if self.waiting.len() == PIECE_BYTES {
                self.pieces.seal(&self.waiting, false, &mut sealed);
                self.waiting.clear();
            }
            let room = PIECE_BYTES - self.waiting.len();
            let (now, later) = file.split_at(room.min(file.len()));
            self.waiting.extend_from_slice(now);
            file = later;
        }
        sealed
    }

    pub fn finish(mut self) -> Vec<u8> {
        let mut sealed = self.push(&[]);
        self.pieces.seal(&self.waiting, true, &mut sealed);
        sealed
    }
}

pub struct AttachmentBlobDecryptor {
    attachment_key: Zeroizing<[u8; 32]>,
    scope: AttachmentBlobScope,
    pieces: Option<Pieces>,
    waiting: Vec<u8>,
}

impl AttachmentBlobDecryptor {
    pub fn new(attachment_key: &[u8; 32], scope: AttachmentBlobScope) -> Self {
        Self {
            attachment_key: Zeroizing::new(*attachment_key),
            scope,
            pieces: None,
            waiting: Vec::with_capacity(PIECE_BYTES + TAG_BYTES),
        }
    }

    /// Everything that comes out of here is authentic. Whether the file is complete, only `finish` tells.
    pub fn push(&mut self, mut sealed: &[u8]) -> Result<Zeroizing<Vec<u8>>, AttachmentBlobError> {
        const WHOLE: usize = PIECE_BYTES + TAG_BYTES;
        let mut file = Zeroizing::new(Vec::with_capacity(sealed.len() + PIECE_BYTES));
        while !sealed.is_empty() {
            let needed = match &mut self.pieces {
                None => HEADER_BYTES,
                Some(pieces) => {
                    if self.waiting.len() == WHOLE {
                        // Something follows, so this one is not the last.
                        pieces.open(&self.waiting, false, &mut file)?;
                        self.waiting.clear();
                    }
                    WHOLE
                }
            };
            let room = needed - self.waiting.len();
            let (now, later) = sealed.split_at(room.min(sealed.len()));
            self.waiting.extend_from_slice(now);
            sealed = later;
            if self.pieces.is_none() && self.waiting.len() == HEADER_BYTES {
                let salt = self.waiting.strip_prefix(NAME.as_slice());
                let salt = salt.ok_or(AttachmentBlobError::Invalid)?;
                self.pieces = Some(Pieces::new(&self.attachment_key, salt, &self.scope)?);
                self.waiting.clear();
            }
        }
        Ok(file)
    }

    /// The end of the file. Without it the rest is only a part.
    pub fn finish(mut self) -> Result<Zeroizing<Vec<u8>>, AttachmentBlobError> {
        let mut pieces = self.pieces.take().ok_or(AttachmentBlobError::Invalid)?;
        let mut file = Zeroizing::new(Vec::with_capacity(self.waiting.len()));
        pieces.open(&self.waiting, true, &mut file)?;
        Ok(file)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: [u8; 32] = [0x22; 32];

    fn scope(vault_id: &str) -> AttachmentBlobScope {
        AttachmentBlobScope::new(vault_id.into(), "attachment-7".into(), "user-9".into())
    }

    fn seal(file: &[u8], steps: usize) -> Vec<u8> {
        let mut encryptor = AttachmentBlobEncryptor::new(&KEY, &scope("vault-a")).unwrap();
        let mut sealed = Vec::new();
        for part in file.chunks(steps) {
            sealed.extend(encryptor.push(part));
        }
        sealed.extend(encryptor.finish());
        sealed
    }

    fn open_in(
        sealed: &[u8],
        steps: usize,
        vault_id: &str,
    ) -> Result<Vec<u8>, (AttachmentBlobError, Vec<u8>)> {
        let mut decryptor = AttachmentBlobDecryptor::new(&KEY, scope(vault_id));
        let mut file = Vec::new();
        for part in sealed.chunks(steps) {
            match decryptor.push(part) {
                Ok(opened) => file.extend_from_slice(&opened),
                Err(error) => return Err((error, file)),
            }
        }
        match decryptor.finish() {
            Ok(last) => {
                file.extend_from_slice(&last);
                Ok(file)
            }
            Err(error) => Err((error, file)),
        }
    }

    fn open(sealed: &[u8]) -> Result<Vec<u8>, (AttachmentBlobError, Vec<u8>)> {
        open_in(sealed, 10_007, "vault-a")
    }

    fn file(length: usize) -> Vec<u8> {
        (0..length).map(|at| (at % 251) as u8).collect()
    }

    #[test]
    fn a_file_of_any_length_opens_whatever_the_steps_are() {
        const P: usize = PIECE_BYTES;
        for length in [
            0,
            1,
            15,
            16,
            17,
            P - 1,
            P,
            P + 1,
            2 * P - 1,
            2 * P,
            2 * P + 1,
            3 * P + 5,
        ] {
            let file = file(length);
            for steps in [1_000, P - 1, P, P + 1, P + TAG_BYTES, 5 * P] {
                let sealed = seal(&file, steps);
                assert_eq!(
                    Some(sealed.len() as u64),
                    sealed_attachment_length(length as u64)
                );
                assert!(
                    open_in(&sealed, steps, "vault-a").unwrap() == file,
                    "{length} {steps}"
                );
            }
        }
        let sealed = seal(b"byte by byte", 1);
        assert_eq!(open_in(&sealed, 1, "vault-a").unwrap(), b"byte by byte");
    }

    #[test]
    fn the_same_file_is_never_sealed_the_same_way() {
        assert_ne!(seal(b"file", 9), seal(b"file", 9));
    }

    /// Whoever stores the file may change it and look when the reader stops. It stops at the end of the
    /// changed piece, whatever the change is, and nothing of that piece comes out.
    #[test]
    fn a_change_says_nothing_about_the_content_and_nothing_of_it_comes_out() {
        let file = file(2 * PIECE_BYTES + 100);
        let sealed = seal(&file, PIECE_BYTES);
        let second = HEADER_BYTES + PIECE_BYTES + TAG_BYTES;
        for place in [
            second,
            second + 1,
            second + 40_000,
            second + PIECE_BYTES + 3,
        ] {
            for change in [1, 2, 0x20, 0x80, 0xff] {
                let mut changed = sealed.clone();
                changed[place] ^= change;
                let mut decryptor = AttachmentBlobDecryptor::new(&KEY, scope("vault-a"));
                let mut opened = Vec::new();
                let stopped = changed
                    .chunks(1)
                    .position(|byte| match decryptor.push(byte) {
                        Ok(part) => {
                            opened.extend_from_slice(&part);
                            false
                        }
                        Err(error) => {
                            assert_eq!(error, AttachmentBlobError::NotAuthentic);
                            true
                        }
                    });
                assert_eq!(
                    stopped,
                    Some(second + PIECE_BYTES + TAG_BYTES),
                    "{place} {change}"
                );
                assert!(opened == file[..PIECE_BYTES]);
            }
        }
    }

    #[test]
    fn pieces_cannot_be_left_out_exchanged_repeated_or_added() {
        let whole = PIECE_BYTES + TAG_BYTES;
        let sealed = seal(&file(3 * PIECE_BYTES + 100), PIECE_BYTES);
        let (header, pieces) = sealed.split_at(HEADER_BYTES);
        let pieces: Vec<&[u8]> = pieces.chunks(whole).collect();
        let of = |order: &[usize]| {
            let chosen = order.iter().map(|at| pieces[*at]);
            [header]
                .into_iter()
                .chain(chosen)
                .collect::<Vec<_>>()
                .concat()
        };
        assert!(open(&of(&[0, 1, 2, 3])).is_ok());
        for order in [
            &[][..],
            &[0],
            &[0, 1, 2],
            &[1, 2, 3],
            &[0, 2, 3],
            &[1, 0, 2, 3],
            &[0, 0, 1, 2, 3],
            &[0, 1, 2, 3, 3],
        ] {
            assert!(open(&of(order)).is_err(), "{order:?}");
        }
        // An end of its own after a file that fills its last piece.
        let full = seal(&file(PIECE_BYTES), PIECE_BYTES);
        assert!(open(&[&full[..], &[0; TAG_BYTES]].concat()).is_err());
    }

    #[test]
    fn only_the_whole_file_opens() {
        let sealed = seal(&file(PIECE_BYTES + 100), PIECE_BYTES);
        for length in [
            0,
            7,
            8,
            HEADER_BYTES - 1,
            HEADER_BYTES,
            HEADER_BYTES + 15,
            sealed.len() - 1,
        ] {
            assert!(open(&sealed[..length]).is_err(), "{length}");
        }
        assert!(open(&[&sealed[..], b"x"].concat()).is_err());
        for place in [0, 7, 8, HEADER_BYTES - 1] {
            let mut changed = sealed.clone();
            changed[place] ^= 1;
            assert!(open(&changed).is_err(), "{place}");
        }
    }

    #[test]
    fn a_file_opens_only_where_it_belongs() {
        let sealed = seal(b"file", 9);
        let elsewhere = open_in(&sealed, 9, "vault-b").unwrap_err();
        assert_eq!(elsewhere, (AttachmentBlobError::NotAuthentic, Vec::new()));
        let mut other_key = AttachmentBlobDecryptor::new(&[1; 32], scope("vault-a"));
        assert!(other_key.push(&sealed).unwrap().is_empty());
        assert_eq!(
            other_key.finish().unwrap_err(),
            AttachmentBlobError::NotAuthentic
        );
        // The end of one name is not the start of the next.
        let moved =
            AttachmentBlobScope::new("vault-aa".into(), "ttachment-7".into(), "user-9".into());
        let mut moved = AttachmentBlobDecryptor::new(&KEY, moved);
        moved.push(&sealed).unwrap();
        assert!(moved.finish().is_err());
    }

    /// Made with Node's `crypto` out of the description at the top of this file.
    #[test]
    fn a_fixed_file_is_sealed_and_opens_as_ever() {
        use sha2::Digest;
        let salt: Vec<u8> = (0x40..0x60).collect();
        let encrypt = |file: &[u8]| {
            let salt = salt.clone().try_into().unwrap();
            let encryptor = AttachmentBlobEncryptor::with_salt(&KEY, &scope("vault-a"), salt);
            let mut encryptor = encryptor.unwrap();
            let mut sealed = encryptor.push(file);
            sealed.extend(encryptor.finish());
            sealed
        };
        assert_eq!(
            hex::encode(encrypt(b"raw attachment bytes\0")),
            include_str!("vectors/attachment.txt")
                .lines()
                .next()
                .unwrap()
        );
        let large = encrypt(&file(2 * PIECE_BYTES + 100));
        assert_eq!(
            hex::encode(Sha256::digest(&large)),
            include_str!("vectors/attachment.txt")
                .lines()
                .nth(1)
                .unwrap()
        );
        assert!(open(&large).unwrap() == file(2 * PIECE_BYTES + 100));
    }
}
