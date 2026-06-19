use engine::{derive_packet, derive_stream_type};
use engine::networking::common::packet::ClientId;

derive_packet! {
    /// Test packet
    pub enum Message {
        Test1 { num: i32 },
        Test2 { num: f32 },
        ClientToServerTest { str: String },
    }

    pub enum ChatMessage {
        ChatMessage { str: String },
        BroadcastChatMessage { str: String, src: ClientId },
    }

    /// Example for what a VOIP packet that goes on its own stream would look like.
    /// This is not meant to be implemented any time soon and only acts as a example.
    pub struct VOIPMessage {
        payload: Vec<u8>,
    }
}

derive_stream_type! {
    /// This enum determines how the accepter should understand and decode the messages.
    /// It can be any arbitrary type that implements some basic traits
    // It is wrapped in derive_packet! only because it needs to be sendable inside packets, it should not be used for a stream on its own.
    pub enum StreamType {
        Message,
        ChatMessage,
        // Again - this is unimplemented and just exists as an example
        VOIPMessage,
    }
}