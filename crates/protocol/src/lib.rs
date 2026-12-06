//! Protocolo compartido entre el editor y el runtime.

use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct StudioMessage {
    pub protocol_version: u32,
    pub message_id: String,
    pub kind: String,
    pub payload: String,
}

impl StudioMessage {
    pub fn new(
        message_id: impl Into<String>,
        kind: impl Into<String>,
        payload: impl Into<String>,
    ) -> Self {
        Self {
            protocol_version: PROTOCOL_VERSION,
            message_id: message_id.into(),
            kind: kind.into(),
            payload: payload.into(),
        }
    }

    pub fn encode(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    pub fn decode(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_survives_serialization_roundtrip() {
        let original = StudioMessage::new("test-1", "ping", "hola");
        let json = original.encode().expect("debe serializar");
        let decoded = StudioMessage::decode(&json).expect("debe deserializar");

        assert_eq!(original, decoded);
    }
}
