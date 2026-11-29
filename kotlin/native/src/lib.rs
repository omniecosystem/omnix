//! JNI adapter for the Omnix Kotlin host.

mod android_jni;

#[cfg(feature = "agent")]
use engine::agent_hosting;
#[cfg(feature = "nexus-android-jni")]
use engine::nexus;
#[cfg(any(feature = "storage-rusqlite", feature = "storage-qdrant"))]
use engine::storage;
use engine::{api as host_api, core, hosting, session, workflow_hosting};
