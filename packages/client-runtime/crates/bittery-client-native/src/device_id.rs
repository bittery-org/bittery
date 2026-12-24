//! Which Device this is, for the list of Devices at the Server.

use std::path::Path;

/// The Server shows this app as one Device by this id. It is no secret and opens nothing.
pub fn device_id(directory: &Path) -> std::io::Result<String> {
    let path = directory.join("device-id");
    match std::fs::read_to_string(&path) {
        Ok(id) if !id.trim().is_empty() => Ok(id.trim().into()),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => {
            let id = bittery_crypto_core::generate_uuid();
            std::fs::write(&path, &id)?;
            Ok(id)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::device_id;

    #[test]
    fn a_device_keeps_its_id_and_an_empty_file_gets_a_new_one() {
        let directory = tempfile::tempdir().unwrap();
        let id = device_id(directory.path()).unwrap();
        assert_eq!(device_id(directory.path()).unwrap(), id);
        std::fs::write(directory.path().join("device-id"), "").unwrap();
        let next = device_id(directory.path()).unwrap();
        assert!(!next.is_empty() && next != id);
    }
}
