//! JNI adapter for the Omnix Kotlin host.

mod android_jni;

#[cfg(all(feature = "matter-android-journal", target_os = "android"))]
use omnix_nexus::matter::pairing_store::PairingStore;
#[cfg(all(feature = "matter-android-journal", target_os = "android"))]
#[path = "../../../modules/omnix_nexus/android/native/android_pairing_store.rs"]
mod android_pairing_store;

#[cfg(feature = "agent")]
use engine::agent_hosting;
#[cfg(feature = "nexus-android-jni")]
use engine::nexus;
#[cfg(any(feature = "storage-rusqlite", feature = "storage-qdrant"))]
use engine::storage;
use engine::{api as host_api, core, hosting, session, workflow_hosting};
