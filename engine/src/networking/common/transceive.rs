use std::error::Error;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tracing::{debug, error};

use super::ValidPacket;

/// Listen to quinn:RecvStream for new messages and return them
/// Returns None when the stream closes
pub async fn receive_message<T: ValidPacket>(recv: &mut quinn::RecvStream) -> Result<T, Box<dyn Error + Send + Sync + 'static>> {
    // Read length of message
    let len = recv.read_u16().await?;
    // Read message
    let mut buf = vec![0u8; len as usize];
    recv.read_exact(&mut buf).await?;

    // Decode message
    let message = minicbor_serde::from_slice::<T>(&buf)?;
    debug!("GOT {:?} ({} bytes)", message, len);

    Ok(message)
}

/// Listen for messages showing up in `send_rx` and return them.
/// Returned messages should be serialized and sent on a quinn:SendStream
/// Returns Err when send_rx closes
pub async fn await_message_to_send<T: ValidPacket>(send_rx: &mut tokio::sync::broadcast::Receiver<T>) -> Result<T, Box<dyn Error + Send + Sync + 'static>> {
    // Receive message from channel 
    return match send_rx.recv().await {
        Ok(message) => Ok(message),
        // On channel close
        Err(e) => return Err(Box::new(e)),
    };
}

/// Serialize message
/// Returns Err if serialization failed
pub async fn serialize_message<T: ValidPacket>(message: T) -> Result<Vec<u8>, Box<dyn Error + Send + Sync + 'static>> {
    // Serialize message
    return match minicbor_serde::to_vec(&message) {
        Ok(serialized) => Ok(serialized),
        Err(e) => {
            error!("Failed to encode {message:?} with error {e}. Skipping.");
            return Err(Box::new(e));
        },
    };
}

/// Sends a vec of bytes into the stream
/// Returns Err if the stream closes
pub async fn send_bytes_into_stream(send: &mut quinn::SendStream, bytes: &Vec<u8>) -> Result<usize, Box<dyn Error + Send + Sync + 'static>> {
    let len = bytes.len();
    send.write_u16(len as u16).await?;
    send.write_all(bytes).await?;
    send.flush().await?;
    Ok(len+2)
}

/// Listen for `send_rx` being sent packets and send them into `send`
pub async fn await_and_send_message<T: ValidPacket>(send: &mut quinn::SendStream, send_rx: &mut tokio::sync::broadcast::Receiver<T>) -> Result<(T, usize), Box<dyn Error + Send + Sync + 'static>> {
    let message: T = await_message_to_send(send_rx).await?;
    let serialized = serialize_message(message.clone()).await?;
    let wrote_len = send_bytes_into_stream(send, &serialized).await?;
    return Ok((message, wrote_len));
}