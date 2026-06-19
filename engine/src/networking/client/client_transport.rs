use std::{
    error::Error, net::{IpAddr, Ipv4Addr, SocketAddr}, sync::Arc
};

use quinn::{crypto::rustls::QuicClientConfig, ClientConfig, Connection, Endpoint};
use tokio::sync::{broadcast, Mutex};
use tracing::{debug, error, info, span, trace, Instrument, Level};

use super::SkipServerVerification;

use crate::networking::common::{
    packet::{ClientId, StreamEvent}, ValidPacket, WrappedStream
};

use super::super::common::{packet::InternalMessage, ValidStreamType};

#[allow(unused)]
pub struct ClientTransport<TVariant> {
    id: ClientId,
    pub connection: Connection,
    endpoint: Endpoint,
    control_stream: Arc<Mutex<WrappedStream<InternalMessage<TVariant>>>>,
    stream_accept_queue: Arc<Mutex<Vec<TVariant>>>,
    queue_updated_tx: broadcast::Sender<()>,
}

impl<TVariant: ValidStreamType> ClientTransport<TVariant> {
    pub async fn new(server_addr: SocketAddr) -> Result<Self, Box<dyn Error + Send + Sync + 'static>> {
        let weird_client_socket_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::new(0,0,0,0)), 0);
        let mut endpoint = Endpoint::client(weird_client_socket_addr)?;

        // Configure client & remove certificate verification
        endpoint.set_default_client_config(ClientConfig::new(Arc::new(QuicClientConfig::try_from(
            rustls::ClientConfig::builder()
                .dangerous()
                .with_custom_certificate_verifier(SkipServerVerification::new())
                .with_no_client_auth(),
        )?)));

        // Connect to server
        info!("Connecting to server...");
        let connection = endpoint
            .connect(server_addr, "localhost")?
            .await?;
        info!("connected: addr={}", connection.remote_address());

        // Directly accept first stream, its the control stream
        let control_stream: WrappedStream<InternalMessage<TVariant>> = WrappedStream::accept_from_connection(&connection).await
            .ok().ok_or("Failed to accept control stream")?;

        let (sender, mut receiver) = control_stream.create_transceiver_pair();

        // Receive client ID from server
        let my_id = match receiver.recv().await? {
            InternalMessage::<TVariant>::WelcomeClient { client_id } => client_id,
            _ => return Err("Expected client ID from server".into()),
        };
        info!("Got client id {} from server", my_id.0);

        let (queue_updated_tx, _) = broadcast::channel::<()>(16);
        let stream_accept_queue: Arc<Mutex<Vec<TVariant>>> = Arc::new(Mutex::new(Vec::new()));

        // Spawn a task to handle incoming control messages
        let span = span!(Level::DEBUG, "InternalMessage listener");
        let stream_accept_queue_clone = stream_accept_queue.clone();
        let queue_updated_tx_clone = queue_updated_tx.clone();
        tokio::spawn(async move {
            loop {
                match receiver.recv().await {
                    Ok(InternalMessage::<TVariant>::StreamEvent(StreamEvent::New(stream_type))) => {
                        info!("Received request for new stream of type: {:?}", stream_type);
                        
                        // Auto-accept all stream requests for now
                        // TODO: maybe add a way to reject streams
                        let accept_message = InternalMessage::<TVariant>::StreamEvent(StreamEvent::Accept { stream_type });
                        if let Err(e) = sender.send(accept_message) {
                            error!("Failed to send stream accept: {}", e);
                            break;
                        }
                        
                        // Add stream_type to queue to be accepted later
                        // Push this value to the queue
                        trace!("Awaiting lock on stream_accept_queue...");
                        let mut queue = stream_accept_queue_clone.lock().await;
                        trace!("Got lock on event queue, pushing new.");
                        queue.push(stream_type);
                        debug!("Stream to-be-accepted appended to queue");
                        // Listeners only need to be alerted of updates to the first element of the queue
                        // The listeners are only ever checking the first element so appending an element to the
                        // queue doesn't change that (unless the queue was is empty)
                        if queue.len() == 1 {
                            trace!("Firing queue updated event");
                            if let Err(e) = queue_updated_tx_clone.send(()) {
                                error!("Failed to broadcast stream queue changed message: {e}");
                            }
                        }
                    },
                    Ok(other) => {
                        info!("Received control message: {:?}", other);
                    },
                    Err(e) => {
                        error!("Control stream error: {}", e);
                        break;
                    }
                }
            }
            error!("Control stream handler exited");
        }.instrument(span));

        Ok(Self {
            id: my_id,
            connection,
            endpoint,
            control_stream: Arc::new(Mutex::new(control_stream)),
            stream_accept_queue,
            queue_updated_tx,
        })
    }

    /// Accept a stream of a specific type, returns when the server requests it
    pub async fn accept_stream<T: ValidPacket>(&self, expected_type: TVariant) -> Result<WrappedStream<T>, Box<dyn Error + Send + Sync>> {
        // Await
        let span = span!(Level::DEBUG, "waiting_for", stream = ?expected_type);
        let mut queue_updated = self.queue_updated_tx.subscribe();

        return async {
            debug!("Waiting for server to open stream...");
            loop {
                trace!("Checking 0th element in queue...");
                {
                    let mut queue = self.stream_accept_queue.lock().await;
                    let value = queue.get(0);
                    trace!("GOT: {:?}", value);
                    if value.is_some() && *value.unwrap() == expected_type {
                        queue.remove(0);
                        break
                    }
                }
    
                queue_updated.recv().await?;
            };

            // Now accept the stream
            trace!("Accepting stream...");
            let stream = WrappedStream::accept_from_connection(&self.connection).await;
            trace!("Accepted stream.");
            self.queue_updated_tx.send(())?;
            debug!("Accepted stream.");
            return stream;
        }.instrument(span).await;
    }

    /// Wait for any stream to be opened by the server, not recommended for most uses
    pub async fn accept_any_stream<T: ValidPacket>(&self) -> Result<WrappedStream<T>, Box<dyn Error + Send + Sync>> {
        WrappedStream::accept_from_connection(&self.connection).await
    }

    // pub async fn accept_stream_non_blocking<T: ValidPacket>(&self, expected_type: TVariant) -> oneshot::Receiver<Option<WrappedStream<T>>> {
    //     let (tx, rx) = oneshot::channel::<Option<WrappedStream<T>>>();
    //     tokio::spawn(async move {
    //         let result = match self.accept_stream::<T>(expected_type).await {
    //             Ok(stream) => Some(stream),
    //             Err(e) => {
    //                 error!("Failed to accept stream {e}");
    //                 None
    //             }
    //         };
    //         tx.send(result);
    //     });
    //     return rx;
    // }

    pub fn my_id(&self) -> ClientId {
        return self.id
    }

    pub async fn close(self) {
        drop(self.connection);
        self.endpoint.wait_idle().await;
    }
}