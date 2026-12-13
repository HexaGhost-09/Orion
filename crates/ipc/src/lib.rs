//! Versioned IPC message contracts.
//!
//! Defines validated message envelopes only. Transport, serialization,
//! authentication, handle passing, and OS process management are not implemented.

/// Current protocol version for the initial internal message contract.
pub const IPC_PROTOCOL_VERSION: u16 = 1;
/// Maximum accepted payload size for one message.
pub const MAX_MESSAGE_BYTES: usize = 8 * 1024 * 1024;

/// Logical IPC endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Endpoint {
    Browser,
    Renderer,
    Network,
    Gpu,
    Utility,
}

/// Message category; payload encoding belongs to a future transport layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    Initialize,
    Shutdown,
    Navigate,
    ResourceResponse,
    FrameReady,
    InputEvent,
    Error,
}

/// Validated metadata envelope for a future serialized IPC payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEnvelope {
    pub protocol_version: u16,
    pub message_id: u64,
    pub source: Endpoint,
    pub destination: Endpoint,
    pub kind: MessageKind,
    pub payload: Vec<u8>,
}

impl MessageEnvelope {
    pub fn new(
        message_id: u64,
        source: Endpoint,
        destination: Endpoint,
        kind: MessageKind,
        payload: Vec<u8>,
    ) -> Result<Self, IpcError> {
        if payload.len() > MAX_MESSAGE_BYTES {
            return Err(IpcError::PayloadTooLarge);
        }
        Ok(Self {
            protocol_version: IPC_PROTOCOL_VERSION,
            message_id,
            source,
            destination,
            kind,
            payload,
        })
    }

    pub fn validate(&self) -> Result<(), IpcError> {
        if self.protocol_version != IPC_PROTOCOL_VERSION {
            return Err(IpcError::UnsupportedVersion);
        }
        if self.payload.len() > MAX_MESSAGE_BYTES {
            return Err(IpcError::PayloadTooLarge);
        }
        if self.source == self.destination {
            return Err(IpcError::InvalidRoute);
        }
        Ok(())
    }
}

/// Rejection reason for malformed or unsupported IPC envelopes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IpcError {
    UnsupportedVersion,
    PayloadTooLarge,
    InvalidRoute,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_accepts_valid_cross_process_route() {
        let message = MessageEnvelope::new(
            7,
            Endpoint::Browser,
            Endpoint::Renderer,
            MessageKind::Initialize,
            vec![1, 2, 3],
        )
        .unwrap();
        assert_eq!(message.validate(), Ok(()));
    }

    #[test]
    fn envelope_rejects_same_endpoint_route() {
        let mut message = MessageEnvelope::new(
            7,
            Endpoint::Browser,
            Endpoint::Renderer,
            MessageKind::Initialize,
            vec![],
        )
        .unwrap();
        message.destination = Endpoint::Browser;
        assert_eq!(message.validate(), Err(IpcError::InvalidRoute));
    }
}
