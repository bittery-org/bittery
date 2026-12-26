//! Messages one after the other, each behind its length. Browsers talk to a native program like this, so
//! the native host passes them on as they are.

use tokio::io::{self, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

/// The extension asks short questions.
pub const MOST_FROM_BROWSER: usize = 64 * 1024;
/// Chrome takes no more than this. Only the native host needs it.
#[allow(dead_code)]
pub const MOST_FROM_APP: usize = 1024 * 1024;

/// Fails at the end, and before it makes room for a message that is too long.
pub async fn read(input: &mut (impl AsyncRead + Unpin), most: usize) -> io::Result<Vec<u8>> {
    let mut length = [0; 4];
    input.read_exact(&mut length).await?;
    let length = u32::from_ne_bytes(length) as usize;
    if length == 0 || length > most {
        return Err(io::Error::from(io::ErrorKind::InvalidData));
    }
    let mut message = vec![0; length];
    input.read_exact(&mut message).await?;
    Ok(message)
}

pub async fn write(output: &mut (impl AsyncWrite + Unpin), message: &[u8]) -> io::Result<()> {
    let length = u32::try_from(message.len());
    let length = length.map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    output.write_all(&length.to_ne_bytes()).await?;
    output.write_all(message).await?;
    output.flush().await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_message_arrives_as_it_was() {
        let mut wire = Vec::new();
        write(&mut wire, b"{}").await.unwrap();
        write(&mut wire, "{\"ü\":1}".as_bytes()).await.unwrap();
        let mut input = wire.as_slice();
        assert_eq!(read(&mut input, 100).await.unwrap(), b"{}");
        assert_eq!(read(&mut input, 100).await.unwrap(), "{\"ü\":1}".as_bytes());
        read(&mut input, 100).await.unwrap_err();
    }

    #[tokio::test]
    async fn what_is_too_long_is_refused_before_it_is_read() {
        for length in [0, 101, u32::MAX] {
            let wire = length.to_ne_bytes();
            let refused = read(&mut wire.as_slice(), 100).await.unwrap_err();
            assert_eq!(refused.kind(), io::ErrorKind::InvalidData);
        }
    }
}
