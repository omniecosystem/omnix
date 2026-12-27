// Copyright 2026 The Omnix Authors
// SPDX-License-Identifier: Apache-2.0
import assert from "node:assert/strict";
import { resolve } from "node:path";
import { stat } from "node:fs/promises";
import { openSession, parseTarget, serve } from "./controller_session.mjs";
import { normalizeWindowsInterfaces } from "./windows_interfaces.mjs";
import { pairedNodes, inventorySession } from "./inventory_session.mjs";

// Keep SDK logs off the framed protocol channel. Do not log fabric contents.
const wireWrite = process.stdout.write.bind(process.stdout);
process.stdout.write = (...args) => process.stderr.write(...args);
const send = message => wireWrite(`${JSON.stringify(message)}\n`);
const inventory = process.argv[2] === "--inventory";
assert.equal(process.argv.length, inventory ? 4 : 6);
assert.ok(inventory || process.argv[2] === "--reconnect");
const directory = process.argv[3];
assert.equal(resolve(directory), directory);
assert.ok((await stat(directory)).isDirectory());
const target = inventory ? undefined : parseTarget(process.argv[4], process.argv[5]);
const { Environment, Network } = await import("@matter/main");
const { CommissioningController } = await import("@project-chip/matter.js");
const { OnOffClient } = await import("@matter/main/behaviors/on-off");
const environment = Environment.default;
environment.vars.set("storage.path", directory);
normalizeWindowsInterfaces(environment.get(Network));
const controller = new CommissioningController({
  environment: { environment, id: "rust-host-controller" },
  autoConnect: false,
  adminFabricLabel: "Omnix",
});
let released = false;
try {
  await controller.start();
  const dispatch = inventory ? inventorySession(controller) : await openSession(controller, target, OnOffClient);
  send(inventory
    ? { version: 1, id: 0, kind: "inventory", nodes: pairedNodes(controller) }
    : { version: 1, id: 0, kind: "ready", node: target.nodeId.toString(), endpoint: target.endpointId });
  await serve(process.stdin, dispatch, reply => {
    if (reply.kind === "released") released = true;
    send(reply);
  });
} finally {
  if (!released) await controller.close();
}
