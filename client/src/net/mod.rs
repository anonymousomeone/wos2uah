#![allow(dead_code)]

use engine::networking::client::ClientTransport;
use shared::StreamType;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
mod demo;
pub fn connect_to_server() {
    tokio::spawn(async {
        let server_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 50905);
        let transport: ClientTransport<StreamType> = ClientTransport::new(server_addr)
            .await
            .inspect_err(|e| panic!("{e}"))
            .unwrap();
        let client_id = transport.my_id();
        let transport_arc = Arc::new(transport);
        let transport_clone = transport_arc.clone();

        crate::net::demo::spawn_chat_message_demo(transport_clone, client_id);
        crate::net::demo::spawn_message_demo(transport_arc);
    });
}
