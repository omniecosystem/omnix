#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
# Build-only tooling. Does not launch a device or change host networking.
set -eo pipefail

matter_sdk=${1:?Supply an existing official connectedhomeip checkout}
matter_output=${2:?Supply a new or existing dedicated light build directory}
matter_revision=0fa0eb338e20dad90b269149581c693a970a03cc
matter_jobs=${OMNIX_BUILD_JOBS:-4}

matter_sdk=$(realpath -e -- "$matter_sdk")
matter_output=$(realpath -m -- "$matter_output")
if [[ "$matter_output" == / || "$matter_output" == "$matter_sdk" ]]; then
    echo 'Use a dedicated build output directory, not the SDK root.' >&2
    exit 1
fi
if [[ $(git -C "$matter_sdk" rev-parse HEAD) != "$matter_revision" ]]; then
    echo 'SDK revision differs from the qualified source pin.' >&2
    exit 1
fi
# Preserve the existing Android workspace. Do not reset or replace any files.
# Its Android-only build adjustment does not participate in this Linux target.
matter_changes=$(git -C "$matter_sdk" diff HEAD --name-only)
while IFS= read -r matter_change; do
    if [[ -n "$matter_change" && "$matter_change" != third_party/android_deps/BUILD.gn ]]; then
        echo "Unexpected SDK modification: $matter_change" >&2
        exit 1
    fi
done <<< "$matter_changes"
test -f "$matter_sdk/.environment/activate.sh" || {
    echo 'SDK environment is not prepared. Bootstrap it explicitly first.' >&2
    exit 1
}

# Activate the cached native build environment; do not run bootstrap, package
# installation or submodule fetching implicitly.
export PW_ACTIVATE_SKIP_CHECKS=1
source "$matter_sdk/.environment/activate.sh"
cd "$matter_sdk"
pkg-config --exists openssl glib-2.0 gio-unix-2.0 dbus-1
gn gen --check --fail-on-unused-args --root=examples/lighting-app/linux \
    "$matter_output" \
    --args='is_debug=false symbol_level=0 chip_build_tests=false chip_enable_ble=false chip_config_network_layer_ble=false chip_enable_wifi=false chip_enable_thread=false chip_support_thread_meshcop=false chip_examples_enable_imgui_ui=false'
ninja -C "$matter_output" -j "$matter_jobs" chip-lighting-app
file "$matter_output/chip-lighting-app"
sha256sum "$matter_output/chip-lighting-app"
