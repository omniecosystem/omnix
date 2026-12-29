// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Provider contracts and deterministic selection across enabled runtimes.

use super::*;

#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "litertlm-runtime", feature = "llamacpp")
))]
mod local;
#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "litertlm-runtime", feature = "llamacpp")
))]
pub use local::{LocalModelOptions, LocalModels};

/// A provider is eligible only when it satisfies every requested capability.
#[derive(Debug, Clone)]
pub struct ProviderDescriptor {
    pub id: String,
    pub priority: i32,
    pub formats: BTreeSet<ModelFormat>,
    pub platforms: BTreeSet<TargetPlatform>,
    pub input_modalities: BTreeSet<InputModality>,
    pub thinking: bool,
    pub tools: bool,
}

impl ProviderDescriptor {
    pub(crate) fn supports(&self, request: &ModelRequest) -> bool {
        self.formats.contains(&request.format)
            && self.platforms.contains(&request.platform)
            && request.input_modalities.is_subset(&self.input_modalities)
            && (!request.thinking || self.thinking)
            && (!request.tools || self.tools)
    }
}
/// Core chooses a provider; the provider owns native runtime integration.
pub trait RuntimeProvider: Send + Sync {
    fn descriptor(&self) -> &ProviderDescriptor;
    fn load(&self, request: &ModelRequest, path: &Path) -> Result<Box<dyn LoadedModel>, CoreError>;
}

/// Explicitly registered runtime providers with deterministic selection.
#[derive(Default)]
pub struct RuntimeRegistry {
    providers: Vec<Box<dyn RuntimeProvider>>,
}

impl RuntimeRegistry {
    pub fn register(&mut self, provider: Box<dyn RuntimeProvider>) -> Result<(), CoreError> {
        let descriptor = provider.descriptor();
        if descriptor.id.trim().is_empty()
            || descriptor.formats.is_empty()
            || descriptor.platforms.is_empty()
            || descriptor.input_modalities.is_empty()
        {
            return Err(CoreError::InvalidProvider);
        }
        if self
            .providers
            .iter()
            .any(|p| p.descriptor().id == descriptor.id)
        {
            return Err(CoreError::DuplicateProvider);
        }
        self.providers.push(provider);
        Ok(())
    }

    /// Choose the highest priority compatible provider, breaking ties by
    /// registration order. A pinned provider must satisfy the same requirements.
    pub fn select(&self, request: &ModelRequest) -> Result<&dyn RuntimeProvider, CoreError> {
        if request.input_modalities.is_empty()
            || request
                .preferred_provider
                .as_ref()
                .is_some_and(|id| id.trim().is_empty())
        {
            return Err(CoreError::InvalidRequest);
        }
        let mut selected: Option<&dyn RuntimeProvider> = None;
        for provider in &self.providers {
            let descriptor = provider.descriptor();
            if request
                .preferred_provider
                .as_ref()
                .is_some_and(|id| id != &descriptor.id)
                || !descriptor.supports(request)
            {
                continue;
            }
            // Strictly greater preserves registration order on priority ties.
            if selected.is_none_or(|p| descriptor.priority > p.descriptor().priority) {
                selected = Some(provider.as_ref());
            }
        }
        selected.ok_or(if request.preferred_provider.is_some() {
            CoreError::PreferredProviderUnavailable
        } else {
            CoreError::NoCompatibleProvider
        })
    }

    pub fn load(
        &self,
        request: &ModelRequest,
        path: &Path,
    ) -> Result<Box<dyn LoadedModel>, CoreError> {
        if !path.is_absolute() || path.file_name().is_none() {
            return Err(CoreError::InvalidModelPath);
        }
        // A selected backend failure is returned, never hidden by retrying a
        // different backend that might discard required capabilities.
        self.select(request)?.load(request, path)
    }
}

#[cfg(test)]
mod tests;
