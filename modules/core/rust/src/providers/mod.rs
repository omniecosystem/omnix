// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

//! Opt-in native runtime adapters. The host registers compiled providers explicitly.

#[cfg(all(feature = "litertlm-embeddings", not(target_arch = "wasm32")))]
pub mod litert_embedding;
#[cfg(all(feature = "litertlm-runtime", not(target_arch = "wasm32")))]
pub mod litertlm;
#[cfg(all(feature = "litertlm-embedding-engine", not(target_arch = "wasm32")))]
pub mod litertlm_embedding;
#[cfg(all(feature = "llamacpp", not(target_arch = "wasm32")))]
pub mod llamacpp;
