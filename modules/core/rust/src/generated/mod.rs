// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

#[cfg(all(feature = "litertlm-embeddings", not(target_arch = "wasm32")))]
#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals,
    clippy::useless_transmute,
    clippy::ptr_offset_with_cast
)]
pub(crate) mod litert_embedding_bindings;
#[cfg(all(feature = "litertlm-runtime", not(target_arch = "wasm32")))]
#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals
)]
pub(crate) mod litertlm_bindings;
#[cfg(all(feature = "litertlm-embedding-engine", not(target_arch = "wasm32")))]
#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals
)]
pub(crate) mod litertlm_embedding_bindings;

#[cfg(all(feature = "llamacpp", not(target_arch = "wasm32")))]
#[allow(
    dead_code,
    non_camel_case_types,
    non_snake_case,
    non_upper_case_globals
)]
pub(crate) mod llamacpp_bindings;
