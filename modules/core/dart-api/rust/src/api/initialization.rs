// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0

/// Initialize diagnostics without enabling verbose native tracing.
#[flutter_rust_bridge::frb(init)]
pub fn init_app() {
    flutter_rust_bridge::setup_log_to_console(log::LevelFilter::Info);
    flutter_rust_bridge::setup_backtrace();
}
