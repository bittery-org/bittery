//! One secret in the Credential Manager that stays on this computer. `keyring` can only store one that
//! follows a person to every computer of their company.

use keyring::{credential::CredentialApi, Error, Result};
use std::io;
use windows_sys::Win32::{
    Foundation::{GetLastError, ERROR_NOT_FOUND},
    Security::Credentials::{
        CredDeleteW, CredFree, CredReadW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE,
        CRED_TYPE_GENERIC,
    },
};
use zeroize::{Zeroize, Zeroizing};

#[derive(Debug)]
pub(super) struct LocalCredential {
    /// Both end with a zero.
    target: Vec<u16>,
    user: Vec<u16>,
}

impl LocalCredential {
    pub(super) fn new(identifier: &str, name: &str) -> Self {
        let wide = |text: &str| text.encode_utf16().chain([0]).collect();
        Self {
            target: wide(&format!("{name}.{identifier}")),
            user: wide(name),
        }
    }

    fn read<T>(&self, look: impl FnOnce(&CREDENTIALW) -> T) -> Result<T> {
        let mut found = std::ptr::null_mut();
        // SAFETY: the name ends with a zero, and the system writes one pointer.
        let worked = unsafe { CredReadW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) };
        if worked == 0 {
            return Err(last_error());
        }
        // SAFETY: the system has made it, and nobody uses it after it is freed.
        unsafe {
            let looked = look(&*found);
            if !(*found).CredentialBlob.is_null() {
                let length = (*found).CredentialBlobSize as usize;
                std::slice::from_raw_parts_mut((*found).CredentialBlob, length).zeroize();
            }
            CredFree(found.cast());
            Ok(looked)
        }
    }
}

impl CredentialApi for LocalCredential {
    fn set_secret(&self, secret: &[u8]) -> Result<()> {
        let mut secret = Zeroizing::new(secret.to_vec());
        let credential = CREDENTIALW {
            Type: CRED_TYPE_GENERIC,
            TargetName: self.target.as_ptr().cast_mut(),
            UserName: self.user.as_ptr().cast_mut(),
            CredentialBlobSize: secret.len() as u32,
            CredentialBlob: secret.as_mut_ptr(),
            Persist: CRED_PERSIST_LOCAL_MACHINE,
            ..Default::default()
        };
        // SAFETY: everything it points to lives until the call is over, and the system only reads it.
        match unsafe { CredWriteW(&credential, 0) } {
            0 => Err(last_error()),
            _ => Ok(()),
        }
    }

    fn get_secret(&self) -> Result<Vec<u8>> {
        self.read(|found| {
            if found.CredentialBlob.is_null() {
                return Vec::new();
            }
            let length = found.CredentialBlobSize as usize;
            // SAFETY: the system says how long it is.
            unsafe { std::slice::from_raw_parts(found.CredentialBlob, length) }.to_vec()
        })
    }

    fn delete_credential(&self) -> Result<()> {
        // SAFETY: the name ends with a zero.
        match unsafe { CredDeleteW(self.target.as_ptr(), CRED_TYPE_GENERIC, 0) } {
            0 => Err(last_error()),
            _ => Ok(()),
        }
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

fn last_error() -> Error {
    // SAFETY: it takes nothing and cannot fail.
    match unsafe { GetLastError() } {
        ERROR_NOT_FOUND => Error::NoEntry,
        code => Error::PlatformFailure(io::Error::from_raw_os_error(code as i32).into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CI runs it, with an entry that no app uses.
    #[test]
    #[ignore = "asks the real Credential Manager"]
    fn the_credential_manager_keeps_the_key_on_this_computer() {
        let credential = LocalCredential::new("com.bittery.desktop.test", "bittery_key");
        let _ = credential.delete_credential();
        assert!(matches!(credential.get_secret(), Err(Error::NoEntry)));
        for secret in [[7; 32], [8; 32]] {
            credential.set_secret(&secret).unwrap();
            assert_eq!(credential.get_secret().unwrap(), secret);
        }
        let persists = credential.read(|found| found.Persist).unwrap();
        credential.delete_credential().unwrap();
        assert_eq!(persists, CRED_PERSIST_LOCAL_MACHINE);
        assert!(matches!(
            credential.delete_credential(),
            Err(Error::NoEntry)
        ));
    }
}
