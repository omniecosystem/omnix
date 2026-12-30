"use client";

import { useState } from "react";

const command = "flutter pub add omnix_core";

export function InstallCommand() {
  const [status, setStatus] = useState("");
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setStatus("Copied");
    } catch {
      setStatus("Select the command to copy it manually");
    }
  }

  return (
    <div className="install">
      <code>{command}</code>
      <button type="button" onClick={copy} onBlur={() => setStatus("")} aria-label="Copy Flutter install command">
        <svg width="18" height="18" viewBox="0 0 24 24" stroke="currentColor" fill="none" strokeWidth="1.6" aria-hidden="true">
          <rect x="8" y="8" width="12" height="13" rx="2" />
          <path d="M15 5V4q0-2-2-2H5Q3 2 3 4v9q0 2 2 2h1" />
        </svg>
      </button>
      <small role="status">{status}</small>
    </div>
  );
}
