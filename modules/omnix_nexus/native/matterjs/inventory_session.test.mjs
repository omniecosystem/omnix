// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import { test } from "node:test";
import assert from "node:assert/strict";
import { pairedNodes, inventorySession } from "./inventory_session.mjs";

test("paired inventory is sorted without contacting or modifying devices", () => {
  const nodes = [123n, 2n, 9007199254740993n];
  const controller = { getCommissionedNodes: () => nodes };
  assert.deepEqual(pairedNodes(controller), ["2", "123", "9007199254740993"]);
  assert.deepEqual(nodes, [123n, 2n, 9007199254740993n]);
  assert.deepEqual(pairedNodes({ getCommissionedNodes: () => [] }), []);
});

test("invalid, duplicate or oversized inventory fails rather than truncating", () => {
  for (const nodes of [[0n], [-1n], [18446744073709551615n], ["123"], [123], [1n, 1n], Array.from({ length: 129 }, (_, i) => BigInt(i + 1)), null]) {
    assert.throws(() => pairedNodes({ getCommissionedNodes: () => nodes }));
  }
});

test("inventory session accepts only one explicit shutdown", async () => {
  let closed = 0;
  const dispatch = inventorySession({ close: async () => { closed++; } });
  for (const request of [null, [], { id: 1, op: "set" }, { id: 2, op: "shutdown" }, { id: 1, op: "shutdown", node: "123" }]) {
    await assert.rejects(dispatch(request));
  }
  assert.equal(closed, 0);
  assert.deepEqual(await dispatch({ id: 1, op: "shutdown" }), { version: 1, id: 1, kind: "released" });
  assert.equal(closed, 1);
  await assert.rejects(dispatch({ id: 1, op: "shutdown" }));
});

test("failed SDK shutdown is not reported as released", async () => {
  const dispatch = inventorySession({ close: async () => { throw Error("SDK failure"); } });
  await assert.rejects(dispatch({ id: 1, op: "shutdown" }), /SDK failure/);
});
