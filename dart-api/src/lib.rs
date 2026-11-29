//! Flutter Rust Bridge adapter. Handles and engine behavior live in Omnix.

pub mod api;
mod frb_generated;

#[cfg(all(feature = "android-jni", not(target_arch = "wasm32")))]
#[path = "../../kotlin/native/src/android_jni.rs"]
mod android_jni;
#[cfg(all(
    feature = "android-jni",
    feature = "agent",
    not(target_arch = "wasm32")
))]
use engine::agent_hosting;
#[cfg(all(feature = "android-jni", not(target_arch = "wasm32")))]
use engine::{api as host_api, core, hosting, session, workflow_hosting};
