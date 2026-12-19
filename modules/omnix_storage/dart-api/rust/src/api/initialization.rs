// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    // FRB's template default is Trace, which floods Android's small logcat
    // buffer with JNI calls during database work. Keep useful diagnostics.
    flutter_rust_bridge::setup_log_to_console(log::LevelFilter::Info);
    flutter_rust_bridge::setup_backtrace();
}
