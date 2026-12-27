//! age authenticates the stream, but anyone knowing a public recipient can encrypt SQL to it.
//! Authenticate the producer as well. A separate MAC key stays on the Server, never the identity.
use super::{Failure, HashWriter};
use age::{pq, secrecy::ExposeSecret, Decryptor, Encryptor};
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{self, BufReader, Read, Write},
    path::Path,
};
use zeroize::Zeroizing;

const INVALID: &str = "Wrong backup key or damaged backup. Nothing was changed.";

#[derive(Deserialize, Serialize)]
pub(super) struct Protection {
    recipient: String,
    authentication: [u8; 32],
}

/// Shown once in a trusted terminal or a native dialog. No Debug, logs, arguments or environment.
pub fn new_backup_key() -> Zeroizing<String> {
    Zeroizing::new(
        pq::Identity::generate()
            .to_string()
            .expose_secret()
            .to_owned(),
    )
}

fn identity(key: &str) -> Result<pq::Identity, Failure> {
    key.trim().parse().map_err(|_| INVALID.into())
}

impl Protection {
    pub(super) fn from_key(key: &str) -> Result<Self, Failure> {
        let private = identity(key)?;
        let mut mac =
            Hmac::<Sha256>::new_from_slice(private.to_string().expose_secret().as_bytes())?;
        mac.update(b"bittery-backup-authentication-v1");
        Ok(Self {
            recipient: private.to_public().to_string(),
            authentication: mac.finalize().into_bytes().into(),
        })
    }

    fn authenticate(&self, input: &mut impl Read) -> Result<Hmac<Sha256>, Failure> {
        let mut hash = Sha256::new();
        io::copy(input, &mut HashWriter(&mut hash))?;
        let mut mac = Hmac::<Sha256>::new_from_slice(&self.authentication)?;
        mac.update(&hash.finalize());
        Ok(mac)
    }

    pub(super) fn encrypt(&self, tar: &Path, to: &Path) -> Result<(), Failure> {
        let recipient: pq::Recipient = self.recipient.parse()?;
        // A fresh verifier for this write alone. Nothing retained by the scheduler can open a backup.
        let verifier = pq::Identity::generate();
        let check = verifier.to_public();
        let recipients: [&dyn age::Recipient; 2] = [&recipient, &check];
        let encrypt = Encryptor::with_recipients(recipients.into_iter())?;
        let mut output = encrypt.wrap_output(crate::data_folder::private_file(to)?)?;
        let tag = self
            .authenticate(&mut File::open(tar)?)?
            .finalize()
            .into_bytes();
        output.write_all(&tag)?;
        io::copy(&mut File::open(tar)?, &mut output)?;
        output.finish()?.sync_all()?;

        let (stored, mut data) = open(File::open(to)?, &verifier)?;
        if stored != tag.as_slice() {
            return Err(INVALID.into());
        }
        self.authenticate(&mut data)?.verify_slice(&tag)?;
        Ok(())
    }
}

fn open(source: impl Read, key: &pq::Identity) -> Result<([u8; 32], impl Read), Failure> {
    let source = BufReader::new(source);
    let mut data =
        Decryptor::new_buffered(source)?.decrypt(std::iter::once(key as &dyn age::Identity))?;
    let mut tag = [0; 32];
    data.read_exact(&mut tag)?;
    Ok((tag, data))
}

/// Hash the ciphertext as age reads it. A sync service can replace a pathname
/// at any time, so a second open cannot identify the stream we authenticated.
struct Received {
    file: File,
    digest: Sha256,
}

impl Read for Received {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.file.read(buf)?;
        self.digest.update(&buf[..n]);
        Ok(n)
    }
}

/// Read through the authenticated end, including bytes after the tar terminator, before unpacking.
pub(super) fn decrypt(file: &Path, key: &str, to: &Path) -> Result<String, Failure> {
    let mut received = Received {
        file: File::open(file)?,
        digest: Sha256::new(),
    };
    let (tag, mut input) = open(&mut received, &identity(key)?).map_err(|_| INVALID)?;
    let mut output = crate::data_folder::private_file(to)?;
    io::copy(&mut input, &mut output).map_err(|_| INVALID)?;
    drop(input);
    drop(output);
    Protection::from_key(key)?
        .authenticate(&mut File::open(to)?)?
        .verify_slice(&tag)
        .map_err(|_| INVALID)?;
    Ok(hex::encode(received.digest.finalize()))
}

/// Setup and handoff must be decryptable with the actual paper copy. Verify the
/// whole stream without producing a second, plaintext copy of the archive.
pub(super) fn verify_with_key(file: &Path, key: &str) -> Result<(), Failure> {
    let (tag, mut stream) = open(File::open(file)?, &identity(key)?).map_err(|_| INVALID)?;
    Protection::from_key(key)?
        .authenticate(&mut stream)?
        .verify_slice(&tag)
        .map_err(|_| INVALID.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_folder::{backup, tests::TestFolder};
    use std::fs;
    #[test]
    fn a_recipient_alone_cannot_author_sql_and_a_partial_file_never_stages() {
        let root = TestFolder::ready();
        let key = backup::new_backup_key();
        let source = root.path().join("data");
        let archive = root.path().join("test.bittery");
        fs::write(&source, vec![7; 160_000]).unwrap();
        let mut protection = Protection::from_key(&key).unwrap();
        protection.authentication = [0; 32];
        protection.encrypt(&source, &archive).unwrap();
        let refused = backup::prepare_file(&root, &archive, &key, false, false)
            .err()
            .unwrap();
        assert_eq!(refused.to_string(), INVALID);
        assert!(!root.restore().exists());
        fs::remove_file(&archive).unwrap();
        Protection::from_key(&key)
            .unwrap()
            .encrypt(&source, &archive)
            .unwrap();
        let bytes = fs::read(&archive).unwrap();
        for boundary in [0, 1, 128, 4096, 65_536, bytes.len() - 1] {
            fs::write(&archive, &bytes[..boundary]).unwrap();
            let why = backup::prepare_file(&root, &archive, &key, false, false)
                .err()
                .unwrap();
            assert!(why.to_string().contains("damaged backup"));
            assert!(!root.restore().exists());
            assert_eq!(root.unfinished().read_dir().unwrap().count(), 0);
        }
    }
}
