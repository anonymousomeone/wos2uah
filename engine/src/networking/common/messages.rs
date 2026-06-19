use crate::derive_packet;
use super::packet::ClientId;

// Not a packets themselves, just used inside of packet(s)
derive_packet! {
    pub enum StreamEvent<TVariant> {
        New(TVariant),
        Accept { stream_type: TVariant },
    }
}

// Actual packets!!!
derive_packet! {
    /// Message thats sent between client & server to provide internal functionality to the library.
    /// Generic argument is the enum/string/etc that determines how the accepting side should decode the packet
    pub enum InternalMessage<TVariant> {
        /// Sent to clients when they connect. Alerts them of their ID
        WelcomeClient { client_id: ClientId },
        /// Alerts the other side that a new stream is waiting to be accepted
        StreamEvent(StreamEvent<TVariant>),
        /// Sent to keep the stream open and prevent it from timing out
        KeepAlive,
    }
}