// okay big issue
// how does the client know what stream is just ``.accept()`-ed?
// wait i think its ordered so it should be fine as long as they are opened and accepted in the same order
// I guess we are also going to open streams on the server and accept them on the client?

use std::error::Error;

use quinn::{RecvStream, SendStream};
use tokio::sync::broadcast;
use tracing::trace;
use tracing::{debug, error};

use super::transceive;
use super::ValidPacket;

/// Converts a SendStream & RecvStream to a set of broadcast channels that can be shared between threads.
/// Also handles serialization of <T>
pub struct WrappedStream<T> {
    // For the send stream
    // Threads(multi) -> WrappedStream(single)
    /// This is cloned and sent out to other threads
    send_tx: broadcast::Sender<T>, // TODO: Replace T with additional information like the client it came from

    // For the recv stream
    // WrappedStream(single) -> Threads(multi)
    /// This stays in `WrappedStream`
    recv_tx: broadcast::Sender<T>,

}

impl<T: ValidPacket> WrappedStream<T> {
    /// Wrap an existing stream with packet logic
    fn new(stream: (SendStream, RecvStream)) -> Self {
        // channels -> me          me -> send stream
        let (send_tx, mut send_rx) = broadcast::channel::<T>(512);
        //  recv stream -> me        me -> channels
        let (recv_tx, _) = broadcast::channel::<T>(512);
        //  Send from me             Receive from other
        let (mut send, mut recv) = stream;

        // Handle packets being received through `recv` and forward them to `recv_tx`
        // TODO: Very similar code in global_stream.rs
        // Can't be directly extracted out because the recv_tx channel here expects just message
        let recv_tx_clone = recv_tx.clone();
        tokio::spawn(async move {
            loop {
                if recv_tx_clone.receiver_count() == 0 {
                    trace!("Message receive stream yielding until there are broadcast channel receivers...");
                    tokio::task::yield_now().await;
                    continue;
                }
                match transceive::receive_message::<T>(&mut recv).await {
                    Ok(message) => {
                        let _= recv_tx_clone
                            .send(message.clone())
                            .map_err(|e| error!("Failed to transmit {message:?} on (recv_stream -> channel) channel with error {e}"));
                    },
                    Err(e) => {
                        error!("Failed to receive message on wrapped stream: {e}. Stopping listener.");
                        break;
                    },
                }
            }
        });

        // Listen for `send_rx` being sent packets and send them into `send`
        tokio::spawn(async move { 
            loop {
                match transceive::await_and_send_message(&mut send, &mut send_rx).await {
                    Ok((message, wrote)) => debug!("SENT {message:?} ({wrote} bytes)"),
                    Err(e) => {
                        error!("Failed to send message with error {e}. The stream has been disconnected. Stopping listener.");
                        break;
                    },
                };
            }
        });

        Self {
            send_tx,
            recv_tx,
        }
    }

    /// Calls .open_bi() on the given connection.
    /// Remember to send data through the stream otherwise the other side can't accept the stream
    pub(crate) async fn open_from_connection(connection: &quinn::Connection) -> Result<Self, Box<dyn Error + Send + Sync + 'static>> {
        let stream = connection.open_bi().await?;
        debug!("Opened stream with ID {}", stream.0.id());
        Ok(WrappedStream::new(stream))
    }

    /// Calls .accept_bi() on the given connection.
    /// For this to be able to accept a stream, the stream must first have data sent through it from the opener
    pub(crate) async fn accept_from_connection(connection: &quinn::Connection) -> Result<Self, Box<dyn Error + Send + Sync + 'static>> {
        let stream = connection.accept_bi().await?;
        debug!("Accepted stream with ID {}", stream.0.id());
        Ok(WrappedStream::new(stream))
    }

    // TODO: Implement me
    pub fn close() {
        todo!();
        // Gracefully terminate the stream
        // send.finish().unwrap();
        // info!("closing");
    }

    /// Returns send_tx
    pub fn create_sender(&self) -> broadcast::Sender<T> {
        self.send_tx.clone()
    }

    /// Returns recv_rx by subscribing to recv_tx
    pub fn create_receiver(&self) -> broadcast::Receiver<T> {
        self.recv_tx.subscribe()
    }

    pub fn create_transceiver_pair(&self) -> (broadcast::Sender<T>, broadcast::Receiver<T>) {
        return (self.create_sender(), self.create_receiver());
    }
}