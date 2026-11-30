pub mod api;
mod frb_generated;
#[cfg(all(
    feature = "matter-android",
    feature = "matter-pairing-sqlite",
    target_os = "android"
))]
use nexus::matter::pairing_store::PairingStore;
pub use omnix_nexus as nexus;
#[cfg(all(feature = "matter-android", target_os = "android"))]
#[path = "../../../android/native/android_matter_host.rs"]
mod android_matter_host;
#[cfg(all(
    feature = "matter-android",
    feature = "matter-pairing-sqlite",
    target_os = "android"
))]
#[path = "../../../android/native/android_pairing_store.rs"]
mod android_pairing_store;
