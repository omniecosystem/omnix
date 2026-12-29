// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! File probing, requested capabilities and loaded model lifetime.

use super::*;

/// Inspects a local container, independently of its filename extension.
/// This identifies the container only, not model validity or trust.
pub fn probe_model_format(path: &Path) -> Result<ModelFormat, CoreError> {
    use std::io::Read;
    if !path.is_absolute() {
        return Err(CoreError::InvalidModelPath);
    }
    let mut header = [0u8; 8];
    std::fs::File::open(path)
        .and_then(|mut file| file.read_exact(&mut header))
        .map_err(|_| CoreError::BackendFailure("model-header-unavailable".into()))?;
    if &header[..4] == b"GGUF" {
        // Support the current little-endian GGUF container, not older variants.
        if u32::from_le_bytes(header[4..8].try_into().unwrap()) != 3 {
            return Err(CoreError::BackendFailure("gguf-version-unsupported".into()));
        }
        Ok(ModelFormat::Gguf)
    } else if &header == b"LITERTLM" {
        Ok(ModelFormat::LiteRtLm)
    } else {
        Err(CoreError::BackendFailure("model-format-unknown".into()))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModelFormat {
    LiteRtLm,
    Gguf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InputModality {
    Text,
    Image,
    Audio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetPlatform {
    Android,
    Ios,
    Macos,
    Windows,
    Linux,
    Web,
}

#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "litertlm-runtime", feature = "llamacpp")
))]
pub(crate) fn current_platform() -> Result<TargetPlatform, CoreError> {
    if cfg!(target_os = "windows") {
        Ok(TargetPlatform::Windows)
    } else if cfg!(target_os = "android") {
        Ok(TargetPlatform::Android)
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Ok(TargetPlatform::Macos)
    } else if cfg!(all(target_os = "ios", target_arch = "aarch64")) {
        Ok(TargetPlatform::Ios)
    } else {
        Err(CoreError::NoCompatibleProvider)
    }
}

/// Requirements for one model use. Actual file-format probing belongs to the
/// backend; a declared format never substitutes for validating the artifact.
#[derive(Debug, Clone)]
pub struct ModelRequest {
    pub format: ModelFormat,
    pub platform: TargetPlatform,
    pub input_modalities: BTreeSet<InputModality>,
    pub thinking: bool,
    pub tools: bool,
    /// An explicit provider choice is binding; no silent provider fallback.
    pub preferred_provider: Option<String>,
}

impl ModelRequest {
    /// Probe a local model and request text inference on the specified platform.
    ///
    /// The caller can add requirements or pin a provider before selection.
    /// Header recognition does not validate the model or guarantee runtime support.
    pub fn for_text_file(path: &Path, platform: TargetPlatform) -> Result<Self, CoreError> {
        Ok(Self {
            format: probe_model_format(path)?,
            platform,
            input_modalities: [InputModality::Text].into(),
            thinking: false,
            tools: false,
            preferred_provider: None,
        })
    }
}

/// A backend-owned loaded model. Conversations retain the engine they use.
pub trait LoadedModel: Send {
    fn provider_id(&self) -> &str;
    /// Opens a logical tool conversation for immediate restoration, without prefill.
    /// Unsupported providers reject this request instead of claiming readiness.
    #[cfg(feature = "tools")]
    fn start_tool_conversation_for_restore(
        &self,
        _options: ConversationOptions,
        _tools: Vec<tools::ToolDefinition>,
    ) -> Result<Box<dyn tools::ToolConversation>, CoreError> {
        Err(CoreError::BackendFailure(
            "deferred-tool-preparation-unsupported".into(),
        ))
    }
    /// Opens an explicitly tool-enabled conversation; unsupported providers fail closed.
    #[cfg(feature = "tools")]
    fn start_tool_conversation(
        &self,
        _options: ConversationOptions,
        _tools: Vec<tools::ToolDefinition>,
    ) -> Result<Box<dyn tools::ToolConversation>, CoreError> {
        Err(CoreError::BackendFailure(
            "tool-conversations-unsupported".into(),
        ))
    }
    fn start_conversation(
        &self,
        _options: ConversationOptions,
    ) -> Result<Box<dyn Conversation>, CoreError> {
        Err(CoreError::BackendFailure(
            "conversations-unsupported".into(),
        ))
    }
}
