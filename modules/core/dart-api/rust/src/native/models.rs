// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Dispatch blocking model loads and manage Dart handle IDs.

use super::*;
use omnix_core::{LocalModelOptions, LocalModels};
use std::path::Path;

fn loader() -> &'static LocalModels {
    static LOADER: OnceLock<LocalModels> = OnceLock::new();
    LOADER.get_or_init(Default::default)
}

pub(crate) fn shared_count() -> Result<u32, String> {
    let count = loader().shared_count().map_err(|e| e.to_string())?;
    u32::try_from(count).map_err(|_| "Too many shared models".into())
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
    load_routed_owned(
        model_path,
        Some(library_path),
        context_tokens,
        images,
        audio,
        cache_directory,
        false,
    )
    .await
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
    tokio::task::spawn_blocking(move || {
        let options = LocalModelOptions {
            context_tokens,
            images,
            audio,
            shared,
            cache_directory: cache_directory.map(Into::into),
        };
        let path = Path::new(&model_path);
        let model = match library_path {
            // The explicit API requires a host-approved, ABI-compatible distribution.
            Some(lib) => unsafe { loader().load_with_library(path, options, Path::new(&lib)) },
            None => loader().load(path, options),
        }
        .map_err(|e| e.to_string())?;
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
