#!/usr/bin/env bash
# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
# Short startup check with private /tmp and no host/LAN network access.
set -eo pipefail
umask 077
matter_binary=$(realpath -e -- "${1:?Supply the built official lighting executable}")
test -x "$matter_binary"
for matter_command in bwrap timeout ip grep mktemp; do
    command -v "$matter_command" >/dev/null
done
matter_log=$(mktemp -t omnix-matter-light-smoke.XXXXXX.log)
matter_status=0
# UID 0 is mapped inside a new user namespace, not host root. NET_ADMIN is
# confined to the new network namespace so only its private loopback is enabled.
timeout --signal=TERM --kill-after=5s 12s \
    bwrap --unshare-user --uid 0 --gid 0 --unshare-pid --unshare-net \
    --die-with-parent --new-session --ro-bind / / --proc /proc --dev /dev \
    --tmpfs /tmp --cap-add CAP_NET_ADMIN -- \
    /bin/bash -c 'ip link set lo up && exec "$1" --interface-id lo --secured-device-port 5540 --KVS /tmp/light-kvs --passcode 20202021 --discriminator 3840' \
    matter-light-smoke "$matter_binary" > "$matter_log" 2>&1 || matter_status=$?
printf 'Smoke diagnostics: %s\n' "$matter_log"
if [[ "$matter_status" != 124 ]]; then
    echo "Device did not remain running for the bounded check (exit $matter_status)." >&2
    exit 1
fi
grep -Fq 'Server Listening...' "$matter_log"
grep -Fq 'APP STATUS: Starting event loop' "$matter_log"
grep -Fq 'mDNS service published: _matterc._udp' "$matter_log"
echo 'PASS: official light reached its event loop and commissioning advertisement in an isolated namespace.'
echo 'No controller paired, no command/readback tested, and no host network exposed.'
