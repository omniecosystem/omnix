// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

#![cfg_attr(feature = "sqlite", doc = include_str!("../README.md"))]
#![cfg_attr(
    not(feature = "sqlite"),
    doc = "Independent local persistence. Select sqlite or qdrant explicitly."
)]

#[cfg(all(feature = "qdrant", target_arch = "wasm32"))]
compile_error!("The native Qdrant Edge component is not available on wasm32");

#[cfg(feature = "snapshots")]
mod snapshots;
#[cfg(feature = "snapshots")]
pub use snapshots::ConversationStore;

#[cfg(feature = "sqlite")]
mod relational;
#[cfg(feature = "sqlite")]
pub use relational::{RelationalStore, SqlError, SqlResult, SqlStatement, SqlValue};

#[cfg(feature = "graph")]
mod graph;

#[cfg(all(feature = "qdrant", not(target_arch = "wasm32")))]
mod qdrant;
#[cfg(all(feature = "qdrant", not(target_arch = "wasm32")))]
pub use qdrant::{QdrantStore, VectorHit, VectorProfile};
