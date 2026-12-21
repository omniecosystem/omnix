// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! A host can add a provider for an existing format using only public types.

use omnix_core::{
    CoreError, InputModality, LoadedModel, ModelFormat, ModelRequest, ProviderDescriptor,
    RuntimeProvider, RuntimeRegistry, TargetPlatform,
};
use std::path::Path;

struct HostProvider(ProviderDescriptor);
struct HostModel(String);

impl LoadedModel for HostModel {
    fn provider_id(&self) -> &str {
        &self.0
    }
}

impl RuntimeProvider for HostProvider {
    fn descriptor(&self) -> &ProviderDescriptor {
        &self.0
    }

    fn load(&self, request: &ModelRequest, path: &Path) -> Result<Box<dyn LoadedModel>, CoreError> {
        assert_eq!(request.format, ModelFormat::Gguf);
        assert!(path.is_file());
        Ok(Box::new(HostModel(self.0.id.clone())))
    }
}

#[test]
fn custom_provider_receives_only_compatible_requests() {
    let file = std::env::temp_dir().join(format!("omnix-host-{}.bin", std::process::id()));
    std::fs::write(&file, b"GGUF\x03\0\0\0").unwrap();
    let mut registry = RuntimeRegistry::default();
    let provider = HostProvider(ProviderDescriptor {
        id: "host-text".into(),
        priority: 1,
        formats: [ModelFormat::Gguf].into(),
        platforms: [TargetPlatform::Linux].into(),
        input_modalities: [InputModality::Text].into(),
        thinking: false,
        tools: false,
    });
    registry.register(Box::new(provider)).unwrap();
    let mut request = ModelRequest::for_text_file(&file, TargetPlatform::Linux).unwrap();
    let model = registry.load(&request, &file).unwrap();
    assert_eq!(model.provider_id(), "host-text");
    request.input_modalities.insert(InputModality::Image);
    assert!(matches!(
        registry.load(&request, &file),
        Err(CoreError::NoCompatibleProvider)
    ));
    std::fs::remove_file(file).unwrap();
}
