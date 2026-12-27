// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";

export function parseTarget(node, endpoint) {
  assert.match(node, /^[1-9][0-9]{0,19}$/);
  const nodeId = BigInt(node);
  assert.ok(nodeId <= 0xffffffefffffffffn);
  assert.match(endpoint, /^[1-9][0-9]{0,4}$/);
  const endpointId = Number(endpoint);
  assert.ok(endpointId <= 65535);
  return { nodeId, endpointId };
}

// No commissioning or device creation is reachable through this session.
export async function openSession(controller, target, onOffClient) {
  assert.ok(controller.getCommissionedNodes().some(node => node === target.nodeId), "Node is not in this fabric");
  const peer = await controller.getNode(target.nodeId);
  if (!peer.isConnected) await peer.connect();
  const endpoint = peer.parts.get(target.endpointId);
  assert.ok(endpoint, "Endpoint is not available");
  let lastId = 0;
  let closed = false;
  return async request => {
    assert.ok(!closed, "Session is closed");
    assert.ok(request && typeof request === "object" && !Array.isArray(request));
    assert.ok(Number.isSafeInteger(request.id) && request.id > lastId && request.id <= 0xffffffff);
    lastId = request.id;
    if (request.op === "shutdown") {
      assert.deepEqual(Object.keys(request).sort(), ["id", "op"]);
      closed = true;
      await controller.close();
      return { version: 1, id: request.id, kind: "released" };
    }
    assert.equal(request.node, target.nodeId.toString());
    assert.equal(request.endpoint, target.endpointId);
    if (request.op === "set") {
      assert.deepEqual(Object.keys(request).sort(), ["endpoint", "id", "node", "on", "op"]);
      assert.equal(typeof request.on, "boolean");
      const commands = endpoint.commandsOf(onOffClient);
      if (request.on) await commands.on(); else await commands.off();
      return { version: 1, id: request.id, kind: "ack" };
    }
    assert.equal(request.op, "read");
    assert.deepEqual(Object.keys(request).sort(), ["endpoint", "id", "node", "op"]);
    const { onOff } = await endpoint.getStateOf(onOffClient, ["onOff"]);
    assert.equal(typeof onOff, "boolean");
    return { version: 1, id: request.id, kind: "state", on: onOff };
  };
}

// Bounded byte framing, including split UTF-8 sequences and fragmented input.
export async function serve(input, dispatch, send) {
  let pending = Buffer.alloc(0);
  for await (const chunk of input) {
    let rest = Buffer.from(chunk);
    while (rest.length) {
      const newline = rest.indexOf(10);
      const count = newline < 0 ? rest.length : newline;
      assert.ok(pending.length + count <= 4096, "Request exceeds framing limit");
      pending = Buffer.concat([pending, rest.subarray(0, count)]);
      if (newline < 0) break;
      const reply = await dispatch(JSON.parse(pending.toString("utf8")));
      pending = Buffer.alloc(0);
      send(reply);
      if (reply.kind === "released") return;
      rest = rest.subarray(newline + 1);
    }
  }
  assert.equal(pending.length, 0, "Incomplete request");
}
