// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Resolve model requests and share compatible model handles.

use super::*;

type ArtifactIdentity = (std::path::PathBuf, u64, Option<std::time::SystemTime>);
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct LoadKey {
    model: ArtifactIdentity,
    runtime: Option<ArtifactIdentity>,
    context: u32,
    media: (bool, bool),
    cache: Option<std::path::PathBuf>,
}
static SHARED: OnceLock<omnix_core::ownership::ModelPool<LoadKey>> = OnceLock::new();
fn pool() -> &'static omnix_core::ownership::ModelPool<LoadKey> {
    SHARED.get_or_init(Default::default)
}
fn artifact(path: &str) -> Result<ArtifactIdentity, String> {
    let path = std::path::Path::new(path);
    if !path.is_absolute() || !path.is_file() {
        return Err("An existing absolute artifact path is required".into());
    }
    let path = path
        .canonicalize()
        .map_err(|_| "Artifact identity unavailable")?;
    let metadata = path
        .metadata()
        .map_err(|_| "Artifact identity unavailable")?;
    Ok((path, metadata.len(), metadata.modified().ok()))
}
fn load_key(
    model: &str,
    runtime: Option<&str>,
    context: u32,
    images: bool,
    audio: bool,
    cache: Option<&str>,
) -> Result<LoadKey, String> {
    let cache = cache
        .map(|value| {
            let path = std::path::Path::new(value);
            if !path.is_absolute() || !path.is_dir() {
                return Err("Cache directory must exist and be absolute");
            }
            path.canonicalize()
                .map_err(|_| "Cache identity unavailable")
        })
        .transpose()?;
    Ok(LoadKey {
        model: artifact(model)?,
        runtime: runtime.map(artifact).transpose()?,
        context,
        media: (images, audio),
        cache,
    })
}
pub(crate) fn shared_count() -> Result<u32, String> {
    pool()
        .live_models()
        .map(|count| count as u32)
        .map_err(|error| error.to_string())
}

#[cfg(feature = "litertlm")]
pub(crate) async fn load(
    library_path: String,
    model_path: String,
    context_tokens: u32,
) -> Result<u64, String> {
    load_with_media(library_path, model_path, context_tokens, false, false).await
}

#[cfg(feature = "litertlm")]
pub(crate) async fn load_with_media(
    library_path: String,
    model_path: String,
    context_tokens: u32,
    images: bool,
    audio: bool,
) -> Result<u64, String> {
    load_configured(
        library_path,
        model_path,
        context_tokens,
        images,
        audio,
        None,
    )
    .await
}

#[cfg(feature = "litertlm")]
pub(crate) async fn load_configured(
    library_path: String,
    model_path: String,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: Option<String>,
) -> Result<u64, String> {
    load_configured_owned(
        library_path,
        model_path,
        context_tokens,
        images,
        audio,
        cache_directory,
        false,
    )
    .await
}
#[cfg(feature = "litertlm")]
async fn load_configured_owned(
    library_path: String,
    model_path: String,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: Option<String>,
    shared: bool,
) -> Result<u64, String> {
    if !cfg!(any(target_os = "windows", target_os = "android")) {
        return Err("LiteRT-LM CPU/text is available on Windows and Android arm64".into());
    }
    tokio::task::spawn_blocking(move || {
        use omnix_core::{
            litertlm::LiteRtLmProvider, InputModality, ModelFormat, ModelRequest, RuntimeRegistry,
            TargetPlatform,
        };
        use std::path::Path;
        let key = if shared {
            Some(load_key(
                &model_path,
                Some(&library_path),
                context_tokens.max(1024),
                images,
                audio,
                cache_directory.as_deref(),
            )?)
        } else {
            None
        };
        // This API explicitly requires the host-approved pinned platform C-ABI
        // artifacts. Path validation is not ABI or provenance verification.
        let mut modalities = [InputModality::Text]
            .into_iter()
            .collect::<std::collections::BTreeSet<_>>();
        if images {
            modalities.insert(InputModality::Image);
        }
        if audio {
            modalities.insert(InputModality::Audio);
        }
        let provider = unsafe {
            LiteRtLmProvider::from_library_with_modalities(
                Path::new(&library_path),
                context_tokens,
                modalities.clone(),
            )
        }
        .map_err(|error| error.to_string())?;
        let provider = match cache_directory {
            Some(directory) => provider
                .with_cache_directory(Path::new(&directory))
                .map_err(|error| error.to_string())?,
            None => provider,
        };
        let mut registry = RuntimeRegistry::default();
        registry
            .register(Box::new(provider))
            .map_err(|error| error.to_string())?;
        let load = || {
            registry.load(
                &ModelRequest {
                    format: ModelFormat::LiteRtLm,
                    platform: if cfg!(target_os = "android") {
                        TargetPlatform::Android
                    } else {
                        TargetPlatform::Windows
                    },
                    input_modalities: modalities,
                    thinking: false,
                    tools: false,
                    preferred_provider: None,
                },
                Path::new(&model_path),
            )
        };
        let model: Box<dyn LoadedModel> = match key {
            Some(key) => Box::new(
                pool()
                    .acquire(key, load)
                    .map_err(|error| error.to_string())?,
            ),
            None => load().map_err(|error| error.to_string())?,
        };
        let id = next_id()?;
        models()
            .lock()
            .map_err(|_| "Core registry unavailable")?
            .insert(id, Arc::new(Mutex::new(Some(model))));
        Ok(id)
    })
    .await
    .map_err(|_| "Core worker failed")?
}

#[cfg(not(feature = "litertlm"))]
pub(crate) async fn load(
    _library_path: String,
    _model_path: String,
    _context_tokens: u32,
) -> Result<u64, String> {
    Err("LiteRT-LM runtime is not enabled; enable the litertlm Core feature".into())
}

pub(crate) async fn load_routed(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
) -> Result<u64, String> {
    load_routed_with_media(model_path, library_path, context_tokens, false, false).await
}

pub(crate) async fn load_routed_with_media(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
) -> Result<u64, String> {
    load_routed_configured(
        model_path,
        library_path,
        context_tokens,
        images,
        audio,
        None,
    )
    .await
}

pub(crate) async fn load_routed_configured(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: Option<String>,
) -> Result<u64, String> {
    load_routed_owned(
        model_path,
        library_path,
        context_tokens,
        images,
        audio,
        cache_directory,
        false,
    )
    .await
}
pub(crate) async fn load_routed_owned(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: Option<String>,
    shared: bool,
) -> Result<u64, String> {
    use omnix_core::{probe_model_format, ModelFormat};
    let path = std::path::Path::new(&model_path);
    let format = probe_model_format(path).map_err(|e| e.to_string())?;
    match format {
        ModelFormat::LiteRtLm => {
            if !cfg!(feature = "litertlm") {
                return Err(
                    "LiteRT-LM runtime is not enabled; enable the litertlm Core feature".into(),
                );
            }
            let library_path = match library_path {
                Some(path) => path,
                None => {
                    #[cfg(feature = "litertlm")]
                    {
                        omnix_core::litertlm::LiteRtLmProvider::bundled_library_path()
                            .map_err(|e| e.to_string())?
                            .to_str()
                            .ok_or("Runtime path is not UTF-8")?
                            .to_owned()
                    }
                    #[cfg(not(feature = "litertlm"))]
                    return Err("LiteRT-LM runtime is not enabled".into());
                }
            };
            #[cfg(feature = "litertlm")]
            {
                load_configured_owned(
                    library_path,
                    model_path,
                    context_tokens,
                    images,
                    audio,
                    cache_directory,
                    shared,
                )
                .await
            }
            #[cfg(not(feature = "litertlm"))]
            {
                load(library_path, model_path, context_tokens).await
            }
        }
        ModelFormat::Gguf => {
            load_gguf(
                model_path,
                library_path,
                context_tokens,
                images,
                audio,
                cache_directory,
                shared,
            )
            .await
        }
    }
}

fn validate_gguf_options(
    images: bool,
    audio: bool,
    cache_directory: Option<&str>,
    library_path: Option<&str>,
) -> Result<(), String> {
    if cache_directory.is_some() {
        return Err("Explicit optimized cache directories are supported only by LiteRT-LM".into());
    }
    if images || audio {
        return Err(
            "GGUF media input requires an mtmd adapter and matching projector; not implemented"
                .into(),
        );
    }
    if library_path.is_some() {
        return Err("GGUF uses the compiled runtime; do not supply a LiteRT-LM library".into());
    }
    Ok(())
}

async fn load_gguf(
    model_path: String,
    library_path: Option<String>,
    context_tokens: u32,
    images: bool,
    audio: bool,
    cache_directory: Option<String>,
    shared: bool,
) -> Result<u64, String> {
    validate_gguf_options(
        images,
        audio,
        cache_directory.as_deref(),
        library_path.as_deref(),
    )?;
    #[cfg(not(feature = "llamacpp"))]
    let _ = (model_path, context_tokens, shared);
    #[cfg(feature = "llamacpp")]
    {
        let format = omnix_core::ModelFormat::Gguf;
        if !cfg!(target_os = "windows") {
            return Err("GGUF CPU/text is qualified only on Windows".into());
        }
        tokio::task::spawn_blocking(move || {
            use omnix_core::{
                llamacpp::LlamaCppProvider, InputModality, ModelRequest, RuntimeRegistry,
                TargetPlatform,
            };
            let key = if shared {
                Some(load_key(
                    &model_path,
                    None,
                    context_tokens,
                    false,
                    false,
                    None,
                )?)
            } else {
                None
            };
            let mut registry = RuntimeRegistry::default();
            registry
                .register(Box::new(
                    LlamaCppProvider::new(context_tokens).map_err(|e| e.to_string())?,
                ))
                .map_err(|e| e.to_string())?;
            let load = || {
                registry.load(
                    &ModelRequest {
                        format,
                        platform: TargetPlatform::Windows,
                        input_modalities: [InputModality::Text].into(),
                        thinking: false,
                        tools: false,
                        preferred_provider: None,
                    },
                    std::path::Path::new(&model_path),
                )
            };
            let model: Box<dyn LoadedModel> = match key {
                Some(key) => Box::new(
                    pool()
                        .acquire(key, load)
                        .map_err(|error| error.to_string())?,
                ),
                None => load().map_err(|error| error.to_string())?,
            };
            let id = next_id()?;
            models()
                .lock()
                .map_err(|_| "Core registry unavailable")?
                .insert(id, Arc::new(Mutex::new(Some(model))));
            Ok(id)
        })
        .await
        .map_err(|_| "Core worker failed")?
    }
    #[cfg(not(feature = "llamacpp"))]
    Err("GGUF runtime is not compiled; enable the llamacpp Core feature".into())
}

#[cfg(test)]
mod ownership_key_tests {
    use super::*;
    #[test]
    fn all_current_engine_settings_participate_in_shared_identity() {
        let file = std::env::current_exe().unwrap();
        let path = file.to_str().unwrap();
        let key = load_key(path, Some(path), 1024, false, false, None).unwrap();
        assert_eq!(
            key,
            load_key(path, Some(path), 1024, false, false, None).unwrap()
        );
        assert_ne!(
            key,
            load_key(path, Some(path), 2048, false, false, None).unwrap()
        );
        assert_ne!(
            key,
            load_key(path, Some(path), 1024, true, false, None).unwrap()
        );
        assert_ne!(
            key,
            load_key(path, Some(path), 1024, false, true, None).unwrap()
        );
        assert_ne!(key, load_key(path, None, 1024, false, false, None).unwrap());
        assert_ne!(
            key,
            load_key(
                path,
                Some(path),
                1024,
                false,
                false,
                file.parent().unwrap().to_str()
            )
            .unwrap()
        );
        assert!(load_key("relative", None, 1024, false, false, None).is_err());
        assert!(load_key(path, Some(path), 1024, false, false, Some("relative")).is_err());
    }
}
