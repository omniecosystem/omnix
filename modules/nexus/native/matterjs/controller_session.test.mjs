// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import { test } from "node:test";
import assert from "node:assert/strict";
import { Readable } from "node:stream";
import { openSession, parseTarget, serve } from "./controller_session.mjs";

function fixture() {
  const calls = [];
  let state = false;
  const endpoint = {
    commandsOf: () => ({ on: async () => { calls.push("on"); state = true; }, off: async () => { calls.push("off"); state = false; } }),
    getStateOf: async (_, fields) => { assert.deepEqual(fields, ["onOff"]); calls.push("read"); return { onOff: state }; },
  };
  const peer = { isConnected: false, connect: async () => calls.push("connect"), parts: new Map([[1, endpoint]]) };
  return { calls, endpoint, controller: {
    getCommissionedNodes: () => [123n], getNode: async () => peer,
    close: async () => calls.push("close"),
  } };
}
const target = { nodeId: 123n, endpointId: 1 };
const request = (id, op, extra = {}) => ({ id, op, node: "123", endpoint: 1, ...extra });

test("invalid identifiers are rejected without contacting an SDK", () => {
  for (const node of ["0", "-1", "1e3", " 123", "01", "18446744073709551615"]) assert.throws(() => parseTarget(node, "1"));
  for (const endpoint of ["0", "01", "65536", "-1", "1.5"]) assert.throws(() => parseTarget("123", endpoint));
  assert.deepEqual(parseTarget("123", "1"), target);
});
test("reconnect never commissions an unknown node", async () => {
  const { controller, calls } = fixture();
  await assert.rejects(openSession(controller, { ...target, nodeId: 456n }, {}));
  assert.deepEqual(calls, []);
});
test("commands acknowledge separately from fresh readback and close once", async () => {
  const { controller, calls } = fixture();
  const dispatch = await openSession(controller, target, {});
  assert.deepEqual(await dispatch(request(1, "set", { on: true })), { version: 1, id: 1, kind: "ack" });
  assert.deepEqual(await dispatch(request(2, "read")), { version: 1, id: 2, kind: "state", on: true });
  await dispatch({ id: 3, op: "shutdown" });
  await assert.rejects(dispatch(request(4, "read")));
  assert.deepEqual(calls, ["connect", "on", "read", "close"]);
});
test("wrong targets, unknown fields, invalid values and replay do not execute actions", async () => {
  for (const invalid of [request(1, "set", { on: "true" }), request(1, "read", { node: "456" }), request(1, "read", { endpoint: 2 }), request(1, "read", { path: "secret" }), request(1, "commission")]) {
    const { controller, calls } = fixture();
    const dispatch = await openSession(controller, target, {});
    await assert.rejects(dispatch(invalid));
    assert.deepEqual(calls, ["connect"]);
  }
  const { controller, calls } = fixture();
  const dispatch = await openSession(controller, target, {});
  await dispatch(request(1, "read"));
  await assert.rejects(dispatch(request(1, "set", { on: true })));
  assert.deepEqual(calls, ["connect", "read"]);
});
test("SDK failures and absent read values cannot become success", async () => {
  const { controller, endpoint } = fixture();
  endpoint.getStateOf = async () => ({});
  const dispatch = await openSession(controller, target, {});
  await assert.rejects(dispatch(request(1, "read")));
});
test("framing bounds fragmented and batched input", async () => {
  const messages = [];
  await serve(Readable.from([Buffer.from('{"id":'), Buffer.from('1}\n{"id":2}\n')]), async value => ({ ...value, kind: "ack" }), value => messages.push(value));
  assert.equal(messages.length, 2);
  await assert.rejects(serve(Readable.from([Buffer.alloc(4097, 32)]), async () => {}, () => {}));
  await assert.rejects(serve(Readable.from([Buffer.from('{"id":1}')]), async () => {}, () => {}));
});
