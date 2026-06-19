use std::net::SocketAddr;

use crate::{derive_packet, derive_stream_type};

derive_stream_type! {
    enum MessageVariant {
        Packet,
    }
}
derive_packet! {
    enum Packet {
        Test1 { num: i32 },
        Test2 { num: f32 },
        ClientToServerTest { str: String },
    }
}

#[tokio::test]
async fn test() {
    use std::net::{IpAddr, Ipv4Addr, SocketAddr};

    // Server IP & Port
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 50905);

    tokio::select! {
        _ = run_server(addr) => {},
        _ = run_client(addr) => {},
    };
}

async fn run_server(addr: SocketAddr) {
    use super::super::common::packet::ServerSideEvent;
    use super::super::server::ServerTransport;

    // Create and start the core server stuff
    let transport = ServerTransport::<MessageVariant>::new(addr).unwrap();
    // System events
    let mut events = transport.get_event_listener();
    loop {
        match events.recv().await {
            Ok(ServerSideEvent::ClientConnected { client_id }) => {
                
                // Grab client
                let clients = transport.clients.lock().await;
                let client = clients.get(&client_id).unwrap();

                // Set up stream with this client
                let stream = client.create_stream(MessageVariant::Packet).await.unwrap();
                let (sender, mut receiver) = stream.create_transceiver_pair();

                // Use the created stream to send some messages
                sender.send(Packet::Test2 { num: 3.1415 }).unwrap();
                sender.send(Packet::Test2 { num: 19.84 }).unwrap();
                sender.send(Packet::Test1 { num: 1337 }).unwrap();

                // Receive the 3 response messages
                for _ in 1..3 {
                    receiver.recv().await.unwrap();
                }

                break;
            }
            _ => panic!("Did not receive expected event"),
        }
    }
}

async fn run_client(addr: SocketAddr) {
    use super::super::client::ClientTransport;

    let transport = ClientTransport::new(addr).await.unwrap();
    let stream = transport.accept_stream(MessageVariant::Packet).await.unwrap();

    let (send, mut recv) = stream.create_transceiver_pair();

    // Receive the 3 packets and send response
    for _ in 1..3 {
        // Receive message
        recv.recv().await.unwrap();
        // Send response
        send.send(Packet::ClientToServerTest { str: "omg haiiiii :3".to_string() }).unwrap();
    }
}