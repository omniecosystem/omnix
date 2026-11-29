// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";

// A saved pairing is not evidence that a device is currently reachable.
export function pairedNodes(controller) {
  const nodes = controller.getCommissionedNodes();
  assert.ok(Array.isArray(nodes) && nodes.length <= 128, "Inventory exceeds host limit");
  for (const node of nodes) {
    assert.equal(typeof node, "bigint");
    assert.ok(node > 0n && node <= 0xffffffefffffffffn);
  }
  assert.equal(new Set(nodes).size, nodes.length, "Duplicate paired node");
  return [...nodes].sort((a, b) => a < b ? -1 : a > b ? 1 : 0).map(String);
}

export function inventorySession(controller) {
  let closed = false;
  return async request => {
    assert.ok(!closed && request && typeof request === "object" && !Array.isArray(request));
    assert.deepEqual(Object.keys(request).sort(), ["id", "op"]);
    assert.equal(request.id, 1);
    assert.equal(request.op, "shutdown");
    closed = true;
    await controller.close();
    return { version: 1, id: 1, kind: "released" };
  };
}
