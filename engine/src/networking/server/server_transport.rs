// Server Side

use std::{collections::HashMap, error::Error, net::SocketAddr, sync::Arc, time::Duration};
use crate::networking::common::packet::{ServerSideEvent, ClientId};
use quinn::Connection;
use tokio::{sync::{broadcast, Mutex}, time::sleep};
use tracing::{error, info};

use super::{super::common::{make_server_endpoint, packet::InternalMessage, ValidPacket, ValidStreamType, WrappedStream}, negotiate_stream, GlobalStream};

#[allow(unused)]
pub struct ServerSideClient<TVariant> {
    id: ClientId,
    pub connection: Connection,
    pub(crate) control_stream: Arc<Mutex<WrappedStream<InternalMessage<TVariant>>>>,
    /// Lock to ensure only one stream is being created at a time
    pub(crate) stream_creation_lock: Arc<Mutex<()>>,
}

impl<TVariant: ValidStreamType> ServerSideClient<TVariant> {
    pub async fn create_stream<T: ValidPacket>(&self, stream_type: TVariant) -> Result<WrappedStream<T>, String> {
        // Try and get the client to be ready to accept the stream
        negotiate_stream(self, stream_type).await?;

        // Open the stream (if negotiation fails the previous ? will return error)
        WrappedStream::<T>::open_from_connection(&self.connection)
            .await
            .map_err(|e| { format!("shit {}", e) })
    }
}

pub struct ServerTransport<TVariant> {
    pub clients: Arc<Mutex<HashMap<ClientId, ServerSideClient<TVariant>>>>,
    event_sender: broadcast::Sender<ServerSideEvent>,
}

impl<TVariant: ValidStreamType> ServerTransport<TVariant> {
    pub fn new(server_addr: SocketAddr) -> Result<Self, Box<dyn Error + Send + Sync + 'static>> {       
        // Setup endpoint
        // TODO: Probably make use of server_cert in some way...
        let (endpoint, _server_cert) = make_server_endpoint(server_addr)?;

        // Set up event queue
        let (event_sender, _) = broadcast::channel::<ServerSideEvent>(512);

        let clients = Arc::new(Mutex::new(HashMap::new()));
        let clients_clone = Arc::clone(&clients);
        let event_sender_clone = event_sender.clone();
        // Accept new client connections
        tokio::spawn(async move {
            let mut client_counter: u32 = 0;
            loop {
                // Get incoming connection
                let incoming = match endpoint.accept().await {
                    Some(incoming) => incoming,
                    None => continue,
                };

                // Optionally refuse connection with `incoming.refuse()` if above max connections or something

                info!("Incoming connection: addr={}", incoming.remote_address());

                // TODO: Error handling
                let connection = incoming.await.unwrap();

                let client_id = ClientId(client_counter);
                client_counter += 1;

                // Create the control stream first
                // No need to use TVariant as the client will also inherently know the first stream's type
                let control_stream: WrappedStream<InternalMessage<TVariant>> = match WrappedStream::open_from_connection(&connection).await {
                    Ok(stream) => stream,
                    Err(e) => {
                        error!("Failed to create control stream: {e}");
                        continue;
                    },
                };

                let sender = control_stream.create_sender();

                // Send welcome message w/ client ID
                let result = sender.send(InternalMessage::WelcomeClient { client_id });
                if let Err(e) = result {
                    error!("Failed to send welcome message: {e}");
                    continue;
                }

                // Send KeepAlive messages to prevent stream from timing out
                tokio::spawn(async move {
                    loop {
                        let result = sender.send(InternalMessage::KeepAlive);
                        // If the channel closes then stop sending messages
                        if result.is_err() { break }
                        sleep(Duration::from_millis(4_000)).await;
                    }
                });

                let client = ServerSideClient {
                    id: client_id,
                    connection,
                    control_stream: Arc::new(Mutex::new(control_stream)),
                    stream_creation_lock: Arc::new(Mutex::new(())),
                };

                clients_clone.lock().await.insert(client_id, client);
                let _ = event_sender_clone.send(ServerSideEvent::ClientConnected { client_id })
                    .inspect_err(|e| error!("Failed send event in channel: {e}"));

            }
        });

        info!("Started on address: {server_addr:?} and listening for connections...");

        Ok(Self {
            clients,
            event_sender,
        })
    }

    /// Create a special stream thats actually a group of streams
    /// that are automatically created and destroyed when players leave and join
    pub async fn create_global_stream<T: ValidPacket>(&self, stream_type: TVariant) -> GlobalStream<T> {
        let event_listener = self.get_event_listener();
        GlobalStream::new(stream_type, self.clients.clone(), event_listener).await
    }

    pub fn get_event_listener(&self) -> broadcast::Receiver<ServerSideEvent> {
        self.event_sender.subscribe()
    }
}

#[macro_export]
macro_rules! get_client_from_id {
    ($transport:ident, $client_id:ident) => {
        {
            $transport.clients.lock().await.get(&$client_id).unwrap()
        }
    };
}