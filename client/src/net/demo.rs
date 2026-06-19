#![allow(dead_code)]
use shared::{ChatMessage, Message, StreamType};
use engine::networking::client::ClientTransport;
use std::sync::Arc;
use std::time::Duration;
use tokio::time::sleep;
use tracing::{error, info, span, Instrument, Level};

pub fn spawn_chat_message_demo(transport_clone: Arc<ClientTransport<StreamType>>, client_id: engine::networking::common::packet::ClientId) {
    // Chat message stream
    tokio::spawn(
        async move {
            // Accept the message stream when the server requests it
            let stream = match transport_clone
                .accept_stream::<ChatMessage>(StreamType::ChatMessage)
                .await
            {
                Ok(stream) => {
                    info!("Chat message stream established!");
                    stream
                }
                Err(e) => {
                    error!("Failed to accept chat message stream: {}", e);
                    return;
                }
            };

            // very legit chat messages
            let (send, mut recv) = stream.create_transceiver_pair();
            tokio::spawn(async move {
                loop {
                    match recv.recv().await {
                        Ok(ChatMessage::BroadcastChatMessage { str, src }) => {
                            info!("[Client {src:?}]: {str}")
                        }
                        _ => (),
                    }
                }
            });
            tokio::spawn(async move {
                loop {
                    let _ = send
                        .send(ChatMessage::ChatMessage {
                            str: format!("haiii :3 (i'm {client_id:?})\n mrrp meow!").into(),
                        })
                        .map_err(|e| error!("{e}"));
                    sleep(Duration::from_secs(1)).await;
                }
            });
        }
        .instrument(span!(Level::INFO, "ChatMessageDemo")),
    );
}

pub fn spawn_message_demo(transport_arc: Arc<ClientTransport<StreamType>>) {
    tokio::spawn(async move {
        // Accept the message stream when the server requests it
        let stream = match transport_arc
            .accept_stream::<Message>(StreamType::Message)
            .await
        {
            Ok(stream) => {
                info!("Message stream established!");
                stream
            }
            Err(e) => {
                error!("Failed to accept message stream: {}", e);
                return;
            }
        };

        let (send, mut recv) = stream.create_transceiver_pair();

        loop {
            match recv.recv().await {
                Ok(message) => {
                    info!("Received {message:?}");
                    info!("Sending hello back");
                    let _ = send
                        .send(Message::ClientToServerTest {
                            str: format!("(1/2) Response to {message:?}"),
                        })
                        .map_err(|e| error!("{e}"));
                    let _ = send
                        .send(Message::ClientToServerTest {
                            str: format!("(2/2) Response to {message:?}"),
                        })
                        .map_err(|e| error!("{e}"));
                }
                Err(e) => {
                    error!("Failed to recv message on channel: {e}");
                    break;
                }
            }
        }
    });
}
