use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use shared::{ChatMessage, Message, StreamType};
use engine::networking::{
    common::packet::ServerSideEvent,
    server::{Destination, GlobalStream, ServerTransport},
};
use engine::physics::PhysicsEngine;
use tracing::{error, info};
use tokio::time::{sleep, Duration};
use hecs::World;

pub struct GameState {
    pub world: World,
    pub physics_engine: PhysicsEngine,
    pub tick: u64
}

#[tokio::main]
async fn main() {
    // Setup logging
    tracing::subscriber::set_global_default(
        tracing_subscriber::FmtSubscriber::builder()
            // .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
            .with_max_level(tracing::Level::DEBUG)
            .finish(),
    )
    .unwrap();

    // Start server
    // Server IP & Port
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 50905);
    // Create and start the core server stuff
    let transport = ServerTransport::<StreamType>::new(addr).unwrap();
    let mut events = transport.get_event_listener();

    // intialize gamestate
    let mut game_state = GameState {
        world: World::new(),
        physics_engine: PhysicsEngine::new(),
        tick: 0
    };

    // Create a stream that takes a clients message and echos it to all other clients
    let stream: GlobalStream<ChatMessage> = transport.create_global_stream(StreamType::ChatMessage).await;
    let (chat_message_stream_sender, mut recv) = stream.create_transceiver_pair();
    let chat_message_stream_sender_clone = chat_message_stream_sender.clone();
    tokio::spawn(async move {
        loop {
            match recv.recv().await {
                Ok((ChatMessage::ChatMessage { str }, sender_id)) => {
                    let _ = chat_message_stream_sender_clone
                        .send((ChatMessage::BroadcastChatMessage { str: str, src: sender_id }, Destination::AllExcept(sender_id)))
                        .map_err(|e| error!("{e}"));
                },
                Err(_) => { break; },
                _ => ()
            }
        }
    });

    loop {
        // Events
        match events.recv().await {
            Ok(ServerSideEvent::ClientConnected { client_id }) => {
                // Get the client
                let clients = transport.clients.lock().await;
                let client = clients.get(&client_id).unwrap();

                // Broadcast a chat message that this client joined
                let _ = chat_message_stream_sender
                    .send((ChatMessage::BroadcastChatMessage { str: ("Has jonied the game!").into(), src: client_id }, Destination::All))
                    .map_err(|e| error!("{e}"));

                // Create a message stream using the negotiation protocol
                let stream = match client.create_stream::<Message>(StreamType::Message).await {
                    Ok(stream) => stream,
                    Err(e) => {
                        error!("Failed to create message stream: {}", e);
                        continue;
                    }
                };

                let (sender, mut receiver) = stream.create_transceiver_pair();

                // Spawn a receiver as before
                tokio::spawn(async move {
                    loop {
                        // Receive packets
                        match receiver.recv().await {
                            Ok(message) => info!("Got {:?}", message),
                            Err(err) => {
                                error!("Failed to receive message from channel: {err}");
                                break;
                            },
                        }
                        // probably sleep so we don't busy-loop
                        sleep(Duration::from_millis(10)).await;
                    }
                });

                // Use the created stream to send some messages
                info!("Sending 3.1415");
                let _ = sender.send(Message::Test2 { num: 3.1415 }).map_err(|e| error!("{e}"));
                info!("Sending 19.84");
                let _ = sender.send(Message::Test2 { num: 19.84 }).map_err(|e| error!("{e}"));
                info!("Sending 1337");
                let _ = sender.send(Message::Test1 { num: 1337 }).map_err(|e| error!("{e}"));
            },
            _ => (),
        }
    }
}