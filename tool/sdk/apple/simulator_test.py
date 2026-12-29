# Copyright 2026 The Omnix Authors
# SPDX-License-Identifier: Apache-2.0
"""Retry one stalled simulator launch. Never retry a reported test failure."""
import os
import queue
import re
import signal
import subprocess
import sys
import threading
import time

LAUNCH_TIMEOUT = 300


def monitor(lines, timeout=LAUNCH_TIMEOUT):
    deadline = None
    started = False
    while True:
        remaining = None if deadline is None else max(0, deadline - time.monotonic())
        try:
            line = lines.get(timeout=remaining)
        except queue.Empty:
            return False
        if line is None:
            return True
        print(line, end="", flush=True)
        if re.search(r"\d+:\d+ \+\d+.*: (?!loading )", line) or "[E]" in line:
            started = True
            deadline = None
        elif not started and "Xcode build done" in line:
            deadline = time.monotonic() + timeout


def attempt(device, entry):
    with subprocess.Popen(
        ["flutter", "test", entry, "-d", device, "-r", "expanded"],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
        errors="replace", start_new_session=True,
    ) as process:
        lines = queue.Queue()

        def reader():
            for line in process.stdout:
                lines.put(line)
            lines.put(None)

        threading.Thread(target=reader, daemon=True).start()
        if monitor(lines) or process.poll() is not None:
            return process.wait()
        print("::warning::No test started within five minutes of the Xcode build", flush=True)
        os.killpg(process.pid, signal.SIGTERM)
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            os.killpg(process.pid, signal.SIGKILL)
        return None


def run(device, entry):
    result = attempt(device, entry)
    if result is not None:
        return result
    # Restart only the ephemeral simulator selected by this CI job.
    if os.environ.get("GITHUB_ACTIONS") != "true":
        return 124
    subprocess.run(["xcrun", "simctl", "shutdown", device], timeout=60, check=True)
    subprocess.run(["xcrun", "simctl", "bootstatus", device, "-b"], timeout=300, check=True)
    result = attempt(device, entry)
    return 124 if result is None else result


if __name__ == "__main__":
    sys.exit(run(*sys.argv[1:]))
