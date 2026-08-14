//! Bounded length-prefixed JSON framing for local IPC.

use serde::{Serialize, de::DeserializeOwned};
use std::io;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

use crate::MAX_FRAME_BYTES;

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    #[error("frame size {actual} exceeds maximum {maximum}")]
    TooLarge { actual: usize, maximum: usize },
    #[error("malformed JSON frame: {0}")]
    Malformed(#[from] serde_json::Error),
}

pub async fn read_frame<R, T>(reader: &mut R) -> Result<Option<T>, FrameError>
where
    R: AsyncRead + Unpin,
    T: DeserializeOwned,
{
    let mut length = [0_u8; 4];
    match reader.read(&mut length[..1]).await {
        Ok(0) => return Ok(None),
        Ok(_) => {}
        Err(error) => return Err(error.into()),
    }
    reader.read_exact(&mut length[1..]).await?;
    let length = u32::from_be_bytes(length) as usize;
    if length > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge {
            actual: length,
            maximum: MAX_FRAME_BYTES,
        });
    }
    let mut payload = vec![0; length];
    reader.read_exact(&mut payload).await?;
    Ok(Some(serde_json::from_slice(&payload)?))
}

pub async fn write_frame<W, T>(writer: &mut W, value: &T) -> Result<(), FrameError>
where
    W: AsyncWrite + Unpin,
    T: Serialize,
{
    let payload = serde_json::to_vec(value)?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(FrameError::TooLarge {
            actual: payload.len(),
            maximum: MAX_FRAME_BYTES,
        });
    }
    #[allow(clippy::cast_possible_truncation)]
    writer
        .write_all(&(payload.len() as u32).to_be_bytes())
        .await?;
    writer.write_all(&payload).await?;
    writer.flush().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::{Deserialize, Serialize};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Example {
        value: String,
    }

    #[tokio::test]
    async fn round_trip() {
        let value = Example { value: "ok".into() };
        let mut bytes = Vec::new();
        write_frame(&mut bytes, &value).await.unwrap();
        let mut source = bytes.as_slice();
        assert_eq!(read_frame(&mut source).await.unwrap(), Some(value));
    }

    #[tokio::test]
    async fn oversized_frame_is_rejected_before_payload_read() {
        let bytes = ((MAX_FRAME_BYTES as u32) + 1).to_be_bytes();
        let mut source = bytes.as_slice();
        assert!(matches!(
            read_frame::<_, Example>(&mut source).await,
            Err(FrameError::TooLarge { .. })
        ));
    }

    #[tokio::test]
    async fn partial_length_prefix_is_not_a_clean_eof() {
        let mut source = [0_u8, 0].as_slice();
        assert!(matches!(
            read_frame::<_, Example>(&mut source).await,
            Err(FrameError::Io(error)) if error.kind() == io::ErrorKind::UnexpectedEof
        ));
    }
}
