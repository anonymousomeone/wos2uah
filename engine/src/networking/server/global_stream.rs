use std::{collections::HashMap, sync::Arc};

use tokio::sync::{broadcast::{self, error::RecvError}, Mutex};
use tracing::{debug, error, info_span, trace, Instrument};

use crate::networking::common::{packet::{ClientId, ServerSideEvent}, transceive, ValidPacket, ValidStreamType};

use super::{negotiate_stream, ServerSideClient};

#[derive(Clone)]
pub enum Destination {
    /// The message will be sent to all clients
    All,
    /// The message will be sent to a single client
    Individual (ClientId),
    /// The message will be sent to every client except one
    AllExcept (ClientId),
    /// It works but why on earth would you ever need to use this??
    None,
}

// struct Stream<T: ValidPacket> {
    
// }

pub struct GlobalStream<T: ValidPacket> {
    send_tx: broadcast::Sender<(T, Destination)>, // TODO: Replace T with additional information like the client it came from
    recv_tx: broadcast::Sender<(T, ClientId)>,
}

impl<T: ValidPacket> GlobalStream<T> {
    /// Takes the server's event listener and
    /// creates a new stream when a client connects
    /// and cleans up the stream when they leave.
    /// Works with create_sender & create_receiver
    pub(crate) async fn new<TVariant: ValidStreamType>(
        stream_type: TVariant,
        clients: Arc<Mutex<HashMap<ClientId, ServerSideClient<TVariant>>>>,
        mut event_listener: broadcast::Receiver<ServerSideEvent>
    ) -> Self {
        // Threads -> me          me -> send
        let (send_tx, mut send_rx) = broadcast::channel::<(T, Destination)>(512);
        //  recv -> me        me -> Threads
        let (recv_tx, _) = broadcast::channel::<(T, ClientId)>(512);

        // Take messages received through send_rx, encode them, and broadcast them to be sent
        // TODO: Instead of relying on channels could this instead loop through a list of clients?
        let (serialized_packet_tx, _) = broadcast::channel::<(Vec<u8>, Destination)>(512);
        let serialized_packet_tx_clone = serialized_packet_tx.clone();
        tokio::spawn(async move {
            loop {
                let (message, destination) = match send_rx.recv().await {
                    Ok(v) => v,
                    Err(_) => break
                };

                let serialized = match transceive::serialize_message::<T>(message).await {
                    Ok(serialized) => serialized,
                    Err(_) => break
                };

                if let Err(e) = serialized_packet_tx_clone.send((serialized, destination)) {
                    error!("Failed to send serialized message into channel: {e}");
                }
            }
        });

        // When new clients connect, handle them by creating and managing a stream
        let recv_tx_clone= recv_tx.clone();
        let clients_clone = clients.clone();
        let serialized_packet_tx_clone = serialized_packet_tx.clone();
        tokio::spawn(async move {
            loop {
                match event_listener.recv().await {
                    Ok(ServerSideEvent::ClientConnected { client_id }) => {                   
                        let span = info_span!("connecting", client = ?client_id);
                        let recv_tx_clone= recv_tx_clone.clone();
                        let clients_clone = clients_clone.clone();
                        let serialized_packet_rx_clone = serialized_packet_tx_clone.subscribe();
                        tokio::spawn(async move {
                            handle_client(
                                stream_type,
                                recv_tx_clone,
                                serialized_packet_rx_clone,
                                client_id,
                                clients_clone,
                            ).await;
                        }.instrument(span));
                    },
                    // Ok(ServerSideEvent::ClientDisconnected(disconnect)) => todo!(), // TODO close stream
                    Err(RecvError::Closed) => {
                        break;
                    },
                    _ => (),
                }
            }
        });

        // Handle clients that are already connected
        let clients_lock = clients.lock().await;
        for (client_id, _) in &mut clients_lock.iter() {
            debug!("client {client_id:?} was already connected when global stream was created. Manually adding them.");
            handle_client(
                stream_type,
                recv_tx.clone(),
                serialized_packet_tx.subscribe(),
                client_id.clone(),
                clients.clone(),
            ).await;
        }
       
        Self {
            send_tx,
            recv_tx,
        }
    }

    /// Returns a clone of send_tx
    /// Safe to use in all situations
    pub fn create_sender(&self) -> broadcast::Sender<(T, Destination)> {
        self.send_tx.clone()
    }

    /// Returns recv_rx by subscribing to recv_tx
    /// Can be unsafe, it will only receive messages that are received after it was called
    pub fn create_receiver(&self) -> broadcast::Receiver<(T, ClientId)> {
        self.recv_tx.subscribe()
    }

    /// Returns a tuple of tx & rx
    /// Receiver can be unsafe, it will only receive messages that are received after it was called
    pub fn create_transceiver_pair(&self) -> (broadcast::Sender<(T, Destination)>, broadcast::Receiver<(T, ClientId)>) {
        (self.create_sender(), self.create_receiver())
    }
}

async fn handle_client<T: ValidPacket, TVariant: ValidStreamType>(
    stream_type: TVariant,
    recv_tx: broadcast::Sender<(T, ClientId)>,
    mut serialized_packet_rx: broadcast::Receiver<(Vec<u8>, Destination)>,
    client_id: ClientId,
    clients: Arc<Mutex<HashMap<ClientId, ServerSideClient<TVariant>>>>,
) {
    // Get client from ID
    let clients = clients.lock().await;
    let client = clients.get(&client_id).unwrap();

    let negotiation_result = negotiate_stream(client, stream_type).await;

    if negotiation_result.is_err() {
        error!("Failed to negotiate stream with error {}", negotiation_result.err().unwrap());
        return;
    }

    // Create stream
    let (mut send, mut recv) = match client.connection.open_bi().await {
        Ok(stream) => stream,
        Err(e) => {
            error!("Failed to open stream with error {e}");
            return;
        }
    };

    debug!("Opened global stream #{}", send.id());

    // Handle packets being received and forward them to `recv_tx`
    // TODO: Very similar code in wrapped_stream.rs
    // Can't be directly extracted out because the recv_tx channel here expects (message, source)
    tokio::spawn(async move {
        loop {
            if recv_tx.receiver_count() == 0 {
                trace!("Message receive stream yielding until there are broadcast channel receivers...");
                tokio::task::yield_now().await;
                continue;
            }

            let message = match transceive::receive_message::<T>(&mut recv).await {
                Ok(message) => message,
                Err(e) => {
                    error!("Failed to receive message on global stream: {e}. Closing.");
                    break;
                }
            };

            let _= recv_tx
                // Insert client id into the message
                .send((message, client_id)) 
                .map_err(|e| error!("Failed to transmit message on channel with error {e}"));
        }
    });

    // Handle `serialized_packet_rx` receiving packets to send into `send`
    tokio::spawn(async move { 
        loop {
            // Receive destination and serialized from channel
            let (serialized, destination) = match serialized_packet_rx.recv().await {
                Ok(v) => v,
                Err(_) => break
            };

            // Verify this message is one that should be sent to this client
            let message_is_for_me = match destination {
                Destination::All => true,
                Destination::Individual(destination_id) => destination_id == client_id,
                Destination::AllExcept(exclude_id) => exclude_id != client_id,
                Destination::None => false,
            };
            if !message_is_for_me { continue; }
        
            // Send message into stream
            match transceive::send_bytes_into_stream(&mut send, &serialized).await {
                Ok(sent) => debug!("SENT {sent} bytes to client {client_id:?} (global stream)"),
                Err(_) => break
            }
        }
    });
}