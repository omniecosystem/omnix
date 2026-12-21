// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Native model loading for applications that use the built-in providers.
mod identity;
use super::*;
use identity::{load_key, LoadKey};
use std::path::PathBuf;

/// Options for a built-in native model. Defaults to an independent text engine.
#[derive(Debug, Clone)]
pub struct LocalModelOptions {
    pub context_tokens: u32,
    pub images: bool,
    pub audio: bool,
    /// Existing absolute directory for LiteRT-LM optimizations.
    pub cache_directory: Option<PathBuf>,
    /// Share a compatible engine within this loader. Conversations remain separate.
    pub shared: bool,
}
impl Default for LocalModelOptions {
    fn default() -> Self {
        Self {
            context_tokens: 2048,
            images: false,
            audio: false,
            cache_directory: None,
            shared: false,
        }
    }
}

/// Per-host model pool. Loading performs blocking file and native runtime work.
#[derive(Default)]
pub struct LocalModels {
    pool: crate::ownership::ModelPool<LoadKey>,
}
impl LocalModels {
    /// Count live shared engines in this pool.
    pub fn shared_count(&self) -> Result<usize, CoreError> {
        self.pool.live_models()
    }

    /// Select the compiled runtime from the model header using bundled libraries.
    pub fn load(
        &self,
        path: &Path,
        options: LocalModelOptions,
    ) -> Result<Box<dyn LoadedModel>, CoreError> {
        // No external library override.
        unsafe { self.open(path, options, None) }
    }

    /// Load with a host-supplied LiteRT-LM runtime.
    ///
    /// # Safety
    /// The host must verify the library and dependencies implement the pinned
    /// LiteRT-LM ABI and are trusted code before passing the path.
    pub unsafe fn load_with_library(
        &self,
        path: &Path,
        options: LocalModelOptions,
        library: &Path,
    ) -> Result<Box<dyn LoadedModel>, CoreError> {
        unsafe { self.open(path, options, Some(library)) }
    }

    // Any explicit library has the same safety requirements as load_with_library.
    unsafe fn open(
        &self,
        path: &Path,
        options: LocalModelOptions,
        library: Option<&Path>,
    ) -> Result<Box<dyn LoadedModel>, CoreError> {
        let platform = if cfg!(target_os = "windows") {
            TargetPlatform::Windows
        } else if cfg!(target_os = "android") {
            TargetPlatform::Android
        } else {
            return Err(CoreError::NoCompatibleProvider);
        };
        let mut request = ModelRequest::for_text_file(path, platform)?;
        if options.images {
            request.input_modalities.insert(InputModality::Image);
        }
        if options.audio {
            request.input_modalities.insert(InputModality::Audio);
        }
        let cache = options.cache_directory.as_deref();
        let mut registry = RuntimeRegistry::default();
        let tokens = options.context_tokens;
        let (runtime, context): (Option<PathBuf>, u32) = match request.format {
            ModelFormat::LiteRtLm => {
                #[cfg(not(feature = "litertlm"))]
                return Err(CoreError::BackendFailure(
                    "LiteRT-LM runtime is not enabled; enable the litertlm Core feature".into(),
                ));
                #[cfg(feature = "litertlm")]
                {
                    use crate::litertlm::LiteRtLmProvider;
                    let lib = match library {
                        Some(lib) => lib.to_owned(),
                        None => LiteRtLmProvider::bundled_library_path()?,
                    };
                    // Either the pinned bundle or a host-verified explicit library.
                    let mut provider = unsafe {
                        LiteRtLmProvider::from_library_with_modalities(
                            &lib,
                            tokens,
                            request.input_modalities.clone(),
                        )?
                    };
                    if let Some(dir) = cache {
                        provider = provider.with_cache_directory(dir)?;
                    }
                    registry.register(Box::new(provider))?;
                    (Some(lib), tokens.max(1024))
                }
            }
            ModelFormat::Gguf => {
                validate_gguf_options(options.images, options.audio, cache, library)
                    .map_err(CoreError::BackendFailure)?;
                #[cfg(not(feature = "llamacpp"))]
                return Err(CoreError::BackendFailure(
                    "GGUF runtime is not compiled; enable the llamacpp Core feature".into(),
                ));
                #[cfg(feature = "llamacpp")]
                {
                    if !cfg!(target_os = "windows") {
                        return Err(CoreError::NoCompatibleProvider);
                    }
                    registry.register(Box::new(crate::llamacpp::LlamaCppProvider::new(tokens)?))?;
                    (None, tokens)
                }
            }
        };
        let load = || registry.load(&request, path);
        if !options.shared {
            return load();
        }
        let key = load_key(
            path,
            runtime.as_deref(),
            context,
            options.images,
            options.audio,
            cache,
        )
        .map_err(CoreError::BackendFailure)?;
        Ok(Box::new(self.pool.acquire(key, load)?))
    }
}

fn validate_gguf_options(
    images: bool,
    audio: bool,
    cache_directory: Option<&Path>,
    library_path: Option<&Path>,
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

#[cfg(all(test, any(windows, target_os = "android")))]
mod tests {
    use super::*;

    #[test]
    fn header_overrides_extension_and_rejected_requests_never_enter_pool() {
        let loader = LocalModels::default();
        let path =
            std::env::temp_dir().join(format!("omnix-local-{}.litertlm", std::process::id()));
        std::fs::write(&path, b"GGUF\x03\0\0\0").unwrap();
        for (images, audio, cache_directory, reason) in [
            (true, false, None, "GGUF media"),
            (false, true, None, "GGUF media"),
            (
                false,
                false,
                Some(std::env::temp_dir()),
                "cache directories",
            ),
        ] {
            let options = LocalModelOptions {
                images,
                audio,
                cache_directory,
                shared: true,
                ..Default::default()
            };
            let err = loader.load(&path, options).err().unwrap();
            assert!(err.to_string().contains(reason), "{err}");
        }
        std::fs::write(&path, b"BADMODEL").unwrap();
        let err = loader.load(&path, Default::default()).err().unwrap();
        assert_eq!(
            err,
            CoreError::BackendFailure("model-format-unknown".into())
        );
        assert_eq!(loader.shared_count().unwrap(), 0);
        std::fs::remove_file(path).unwrap();
    }
}
