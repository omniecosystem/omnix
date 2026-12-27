//! JNI adapter for the Android Kotlin SDK. Core is always available.
//! Additional capabilities are selected by the Android build.

mod android_jni;
pub mod api;
pub mod context;
pub mod hosting;
pub mod session;
pub mod workflow_hosting;
use api as host_api;
use omnix_core as core;

#[cfg(feature = "agent")]
pub mod agent;
#[cfg(feature = "agent")]
pub mod agent_hosting;
#[cfg(feature = "agent")]
mod tool_arguments;

#[cfg(feature = "knowledge-local")]
pub mod local_knowledge;
#[cfg(feature = "knowledge-local")]
use omnix_knowledge as knowledge;

#[cfg(feature = "workflow-local")]
pub mod task_runtime;
#[cfg(feature = "workflow-local")]
pub mod workflow_runtime;
#[cfg(feature = "workflow-local")]
use omnix_workflow as workflow;

#[cfg(feature = "nexus-android-jni")]
use omnix_nexus as nexus;
#[cfg(any(feature = "storage-rusqlite", feature = "storage-qdrant"))]
use omnix_storage as storage;
