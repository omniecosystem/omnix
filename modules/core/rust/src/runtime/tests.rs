// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

use super::*;

struct TestProvider(ProviderDescriptor);
impl RuntimeProvider for TestProvider {
    fn descriptor(&self) -> &ProviderDescriptor {
        &self.0
    }
    fn load(&self, _: &ModelRequest, _: &Path) -> Result<Box<dyn LoadedModel>, CoreError> {
        Err(CoreError::BackendFailure("test-load-failure".into()))
    }
}
fn descriptor(id: &str, priority: i32, format: ModelFormat) -> ProviderDescriptor {
    ProviderDescriptor {
        id: id.into(),
        priority,
        formats: [format].into(),
        platforms: [TargetPlatform::Windows].into(),
        input_modalities: [InputModality::Text].into(),
        thinking: false,
        tools: false,
    }
}
fn request() -> ModelRequest {
    ModelRequest {
        format: ModelFormat::LiteRtLm,
        platform: TargetPlatform::Windows,
        input_modalities: [InputModality::Text].into(),
        thinking: false,
        tools: false,
        preferred_provider: None,
    }
}
#[test]
fn empty_registry_fails_explicitly() {
    assert!(matches!(
        RuntimeRegistry::default().select(&request()),
        Err(CoreError::NoCompatibleProvider)
    ));
}
#[test]
fn selects_format_priority_then_registration_order() {
    let mut registry = RuntimeRegistry::default();
    for d in [
        descriptor("wrong-format", 99, ModelFormat::Gguf),
        descriptor("first", 1, ModelFormat::LiteRtLm),
        descriptor("tie", 1, ModelFormat::LiteRtLm),
    ] {
        registry.register(Box::new(TestProvider(d))).unwrap();
    }
    assert_eq!(
        registry.select(&request()).unwrap().descriptor().id,
        "first"
    );
    registry
        .register(Box::new(TestProvider(descriptor(
            "higher",
            2,
            ModelFormat::LiteRtLm,
        ))))
        .unwrap();
    assert_eq!(
        registry.select(&request()).unwrap().descriptor().id,
        "higher"
    );
}
#[test]
fn rejects_duplicate_or_incomplete_registration() {
    let mut registry = RuntimeRegistry::default();
    registry
        .register(Box::new(TestProvider(descriptor(
            "provider",
            0,
            ModelFormat::LiteRtLm,
        ))))
        .unwrap();
    assert_eq!(
        registry.register(Box::new(TestProvider(descriptor(
            "provider",
            1,
            ModelFormat::LiteRtLm
        )))),
        Err(CoreError::DuplicateProvider)
    );
    assert_eq!(
        registry.register(Box::new(TestProvider(descriptor(
            "",
            0,
            ModelFormat::LiteRtLm
        )))),
        Err(CoreError::InvalidProvider)
    );
}
#[test]
fn never_drops_requested_capabilities() {
    let mut registry = RuntimeRegistry::default();
    registry
        .register(Box::new(TestProvider(descriptor(
            "text-only",
            0,
            ModelFormat::LiteRtLm,
        ))))
        .unwrap();
    for changed in 0..4 {
        let mut r = request();
        match changed {
            0 => {
                r.input_modalities.insert(InputModality::Image);
            }
            1 => r.tools = true,
            2 => r.thinking = true,
            _ => r.platform = TargetPlatform::Android,
        }
        assert!(matches!(
            registry.select(&r),
            Err(CoreError::NoCompatibleProvider)
        ));
    }
}
#[test]
fn explicit_preference_is_binding() {
    let mut registry = RuntimeRegistry::default();
    registry
        .register(Box::new(TestProvider(descriptor(
            "available",
            0,
            ModelFormat::LiteRtLm,
        ))))
        .unwrap();
    let mut r = request();
    r.preferred_provider = Some("missing".into());
    assert!(matches!(
        registry.select(&r),
        Err(CoreError::PreferredProviderUnavailable)
    ));
    r.preferred_provider = Some("available".into());
    assert_eq!(registry.select(&r).unwrap().descriptor().id, "available");
}
#[test]
fn validates_requirements_and_path_without_loading() {
    let registry = RuntimeRegistry::default();
    let mut r = request();
    r.input_modalities.clear();
    assert!(matches!(
        registry.select(&r),
        Err(CoreError::InvalidRequest)
    ));
    assert!(matches!(
        registry.load(&request(), Path::new("relative.litertlm")),
        Err(CoreError::InvalidModelPath)
    ));
}
#[test]
fn preserves_backend_failure_without_fallback() {
    let mut registry = RuntimeRegistry::default();
    registry
        .register(Box::new(TestProvider(descriptor(
            "selected",
            0,
            ModelFormat::LiteRtLm,
        ))))
        .unwrap();
    let absolute = std::env::current_dir().unwrap().join("model.litertlm");
    assert!(
        matches!(registry.load(&request(), &absolute), Err(CoreError::BackendFailure(code)) if code == "test-load-failure")
    );
}

#[test]
fn file_routing_filters_incompatible_providers_before_priority_and_pinning() {
    let path = std::env::temp_dir().join(format!("omnix-routing-{}.litertlm", std::process::id()));
    std::fs::write(&path, b"GGUF\x03\0\0\0").unwrap();
    let mut req = ModelRequest::for_text_file(&path, TargetPlatform::Windows).unwrap();
    std::fs::remove_file(path).unwrap();

    let mut registry = RuntimeRegistry::default();
    for candidate in [
        descriptor("wrong-format", 99, ModelFormat::LiteRtLm),
        descriptor("cpu", 1, ModelFormat::Gguf),
        descriptor("accelerated", 5, ModelFormat::Gguf),
    ] {
        registry
            .register(Box::new(TestProvider(candidate)))
            .unwrap();
    }
    assert_eq!(
        registry.select(&req).unwrap().descriptor().id,
        "accelerated"
    );
    req.preferred_provider = Some("cpu".into());
    assert_eq!(registry.select(&req).unwrap().descriptor().id, "cpu");
    req.input_modalities.insert(InputModality::Image);
    assert!(matches!(
        registry.select(&req),
        Err(CoreError::PreferredProviderUnavailable)
    ));
}
