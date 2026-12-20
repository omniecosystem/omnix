//! Android SQLite transport for Omnix Storage.

#[cfg(all(target_os = "android", feature = "sqlite"))]
mod android_relational;
