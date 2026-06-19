use tracing::debug;

use crate::networking::common::{packet::{InternalMessage, StreamEvent}, ValidStreamType};

use super::ServerSideClient;

pub async fn negotiate_stream<TVariant: ValidStreamType>(
    client: &ServerSideClient<TVariant>,
    stream_type: TVariant
) -> Result<(), String> {
    // Acquire the lock to ensure no other stream is being created at the same time
    debug!("Awaiting stream creation lock...");
    let _lock = client.stream_creation_lock.lock().await;

    // Wait for lock on control stream and clone rx & tx
    // TODO: This shouldn't be trying to share the actual control stream. I don't know why gab did that but we can just share the rx & tx
    let control_stream = client.control_stream.lock().await;
    let (send, mut recv) = control_stream.create_transceiver_pair();

    debug!("Sending stream creation request");
    send.send(
        InternalMessage::<TVariant>::StreamEvent(StreamEvent::New(stream_type.clone()))
    ).map_err(|e| format!("Failed to send stream request: {}", e))?;
    
    debug!("Awaiting client's response");
    match recv.recv().await {
        Ok(InternalMessage::<TVariant>::StreamEvent(StreamEvent::Accept { stream_type: accepted_type })) => {
            if accepted_type != stream_type {
                return Err(format!("Client accepted a different stream type: {:?}", accepted_type));
            }

            debug!("Opening stream");
            Ok(())
        },
        Ok(other) => {
            Err(format!("Unexpected response to stream request: {:?}", other))
        },
        Err(e) => {
            Err(format!("Failed to receive response: {}", e))
        }
    }
}