//! Motor de ejecución del juego.
//! Bevy se incorporará después de verificar la estructura WASM.

pub const MODULE_NAME: &str = "AI Game Runtime";

pub fn create_pong() -> protocol::StudioMessage {
    protocol::StudioMessage::new("runtime-1", "pong", "hola desde runtime")
}
