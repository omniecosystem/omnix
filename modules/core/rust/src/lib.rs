// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Native inference provider boundary, independent of Flutter and other modules.
//!
//! No inference backend is registered implicitly. Provider descriptors declare
//! supported formats, targets and features; selection checks requested capabilities.

use std::{collections::BTreeSet, fmt, path::Path};

pub mod embedding;
pub mod execution;
#[cfg(feature = "history")]
pub mod history;
pub mod message;
pub mod ownership;
#[cfg(feature = "tools")]
pub mod tools;
pub mod working_context;
pub use message::{CoreMessage, MessagePart};
#[cfg(all(feature = "model-installation", not(target_arch = "wasm32")))]
pub mod installation;

pub mod conversation;
pub mod model;
pub mod providers;
pub mod runtime;
pub use conversation::*;
pub use model::*;
#[allow(unused_imports)]
pub use providers::*;
pub use runtime::*;

mod generated;

#[cfg(all(test, feature = "litertlm-runtime", windows))]
#[path = "../build_support/native_staging.rs"]
mod native_staging_tests;

#[cfg(not(any(
    feature = "litertlm-runtime",
    feature = "llamacpp",
    feature = "host-provider"
)))]
compile_error!(
    "Omnix Core requires a provider feature: litertlm, litertlm-runtime, llamacpp or host-provider"
);

#[cfg(all(feature = "litertlm-runtime", not(target_arch = "wasm32")))]
mod bundled_runtime;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidProvider,
    DuplicateProvider,
    InvalidRequest,
    NoCompatibleProvider,
    PreferredProviderUnavailable,
    InvalidModelPath,
    /// Backends supply a non-sensitive diagnostic code, not prompt content.
    BackendFailure(String),
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidProvider => write!(f, "Invalid provider registration"),
            Self::DuplicateProvider => write!(f, "Provider already registered"),
            Self::InvalidRequest => write!(f, "Invalid model requirements"),
            Self::NoCompatibleProvider => write!(f, "No compatible inference provider"),
            Self::PreferredProviderUnavailable => write!(f, "Preferred provider unavailable"),
            Self::InvalidModelPath => write!(f, "An absolute model file path is required"),
            Self::BackendFailure(code) => write!(f, "Inference backend failed: {code}"),
        }
    }
}

impl std::error::Error for CoreError {}
