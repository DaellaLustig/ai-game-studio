//! Contratos comunes para proveedores y modelos de inteligencia artificial.
//!
//! Este crate no depende de ningún proveedor concreto.
//! Ollama, servicios compatibles con OpenAI y otros proveedores podrán
//! implementar el mismo contrato.

use serde::{Deserialize, Serialize};
use std::future::Future;
use std::pin::Pin;

pub const MODULE_NAME: &str = "AI Models";

// -----------------------------------------------------------------------------
// CAPACIDADES
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ModelCapability {
    Text,
    StructuredOutput,
    Code,
    Image,
    Audio,
    Video,
    Embeddings,
}

// -----------------------------------------------------------------------------
// INFORMACIÓN DEL PROVEEDOR
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ProviderInfo {
    pub id: String,
    pub display_name: String,
    pub capabilities: Vec<ModelCapability>,
}

impl ProviderInfo {
    pub fn new(
        id: impl Into<String>,
        display_name: impl Into<String>,
        capabilities: Vec<ModelCapability>,
    ) -> Self {
        Self {
            id: id.into(),
            display_name: display_name.into(),
            capabilities,
        }
    }
}

// -----------------------------------------------------------------------------
// PETICIÓN Y RESPUESTA
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct GenerationRequest {
    pub system_prompt: String,
    pub user_prompt: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub temperature: Option<f32>,
}

impl GenerationRequest {
    pub fn new(system_prompt: impl Into<String>, user_prompt: impl Into<String>) -> Self {
        Self {
            system_prompt: system_prompt.into(),
            user_prompt: user_prompt.into(),
            model: None,
            temperature: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct GenerationResponse {
    pub provider: String,
    pub model: String,
    pub content: String,
}

impl GenerationResponse {
    pub fn new(
        provider: impl Into<String>,
        model: impl Into<String>,
        content: impl Into<String>,
    ) -> Self {
        Self {
            provider: provider.into(),
            model: model.into(),
            content: content.into(),
        }
    }
}

// -----------------------------------------------------------------------------
// ERRORES
// -----------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ModelError {
    pub provider: String,
    pub message: String,
}

impl ModelError {
    pub fn new(provider: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            provider: provider.into(),
            message: message.into(),
        }
    }
}

impl std::fmt::Display for ModelError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "Error del proveedor '{}': {}",
            self.provider, self.message
        )
    }
}

impl std::error::Error for ModelError {}

// -----------------------------------------------------------------------------
// CONTRATO DEL PROVEEDOR
// -----------------------------------------------------------------------------

pub trait ModelProvider: Send + Sync {
    fn info(&self) -> ProviderInfo;

    fn generate<'a>(
        &'a self,
        request: &'a GenerationRequest,
    ) -> Pin<Box<dyn Future<Output = Result<GenerationResponse, ModelError>> + Send + 'a>>;
}
