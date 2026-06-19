use super::packet::ClientId;

#[derive(Clone)]
pub enum DisconnectReason {
    ClientInitiated,
    UserInitiated,
    ClientPanic,
    ServerShutdown,
    Timeout,
    ConnectionLost,
    VersionMismatch,
}

#[derive(Clone)]
pub enum Disconnect {
    Reason(DisconnectReason, ClientId),
    Message(String, ClientId),
}

/// Event enum used in a queue on the server
/// Do not attempt to send this through a stream
#[derive(Clone)]
pub enum ServerSideEvent {
    ClientConnected { client_id: ClientId },
    ClientDisconnected(Disconnect),
}