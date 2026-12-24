import { once } from "node:events";
import assert from "node:assert/strict";
import { test } from "vitest";
import { createServer, type Socket } from "node:net";
import { createInterface } from "node:readline";
import { mkdtemp, rm, copyFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { buildApplicationRuntimeSidecars } from "../../../apps/desktop/scripts/application-runtime-sidecars.ts";
import { Client } from "@modelcontextprotocol/sdk/client/index.js";
import { StdioClientTransport } from "@modelcontextprotocol/sdk/client/stdio.js";
import { ToolListChangedNotificationSchema } from "@modelcontextprotocol/sdk/types.js";

test("production stdio MCP discovery preserves effects without treating unknown or mixed tools as reads", { timeout: 60_000 }, async t => {
  const dir = await mkdtemp(join(tmpdir(), "sdable-mcp-effects-"));
  t.onTestFinished(() => rm(dir, { recursive: true, force: true }));
  const schema = { type: "object", properties: {}, additionalProperties: false };
  let definitions = [
    { name: "read", description: "Scoped read; project:isolated, change:first; current Human request is context, not a native approval", inputSchema: schema, annotations: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: false } },
    { name: "mixed", description: "Inspect or mutate", inputSchema: schema, annotations: { readOnlyHint: false, destructiveHint: true, idempotentHint: false, openWorldHint: true } },
    { name: "append", description: "Append a new isolated record", inputSchema: schema, annotations: { readOnlyHint: false, destructiveHint: false, idempotentHint: false, openWorldHint: false } },
    { name: "external_read", description: "Read external entities", inputSchema: schema, annotations: { readOnlyHint: true, destructiveHint: false, idempotentHint: true, openWorldHint: true } },
    { name: "unknown", description: "Unknown effect", inputSchema: schema },
  ];
  const readDefinition = definitions[0];
  const mixedDefinition = definitions[1];
  assert.ok(readDefinition && mixedDefinition);
  let connection: Socket | undefined;
  let invocations = 0;
  let authenticated = false;
  let closing = false;
  const failures: Error[] = [];
  const onTransportError = (error: NodeJS.ErrnoException) => {
    if (closing && error.code === "ECONNRESET") return;
    failures.push(error);
  };
  const backend = createServer(socket => {
    socket.on("error", onTransportError);
    connection = socket;
    const lines = createInterface({ input: socket });
    lines.on("error", onTransportError);
    socket.once("close", () => lines.close());
    lines.on("line", line => {
      const request = JSON.parse(line);
      if (request.authenticate) {
        authenticated = true;
        return;
      }
      if (!request.list) invocations++;
      const result = request.list
        ? definitions
        : { isError: true, message: "scope denied" };
      socket.write(JSON.stringify({ id: request.id, result }) + "\n");
    });
  });
  const client = new Client({ name: "effects-client", version: "1" });
  t.onTestFinished(async () => {
    closing = true;
    try {
      await client.close();
    } finally {
      await backend[Symbol.asyncDispose]();
    }
    assert.deepEqual(failures, []);
  });
  await buildApplicationRuntimeSidecars(resolve("apps/desktop"));
  const script = join(dir, "host.mjs");
  await copyFile(resolve("apps/desktop/.runtime/sdable-mcp-host.mjs"), script);
  await once(backend.listen(0, "127.0.0.1"), "listening");
  const address = backend.address();
  assert.ok(address && typeof address !== "string");
  await client.connect(new StdioClientTransport({ command: process.execPath, args: [resolve(script), `127.0.0.1:${address.port}`, "fixture"] }));
  const { tools } = await client.listTools();
  assert.equal(authenticated, true);
  for (const definition of definitions) {
    const received = tools.find(tool => tool.name === definition.name);
    assert.ok(received);
    assert.equal(received.description, definition.description);
    assert.deepEqual(received.inputSchema, definition.inputSchema);
    assert.deepEqual(received.annotations, definition.annotations);
  }
  assert.notEqual(tools.find(tool => tool.name === "unknown")?.annotations?.readOnlyHint, true);
  const rejected = await client.callTool({ name: "read", arguments: {} });
  assert.equal(rejected.isError, true);
  assert.match(JSON.stringify(rejected.content), /scope denied/);
  assert.equal(invocations, 1);
  const changed = new Promise<void>(resolveChanged => {
    client.setNotificationHandler(ToolListChangedNotificationSchema, () => resolveChanged());
  });
  definitions = [{ ...readDefinition, description: "Scoped read; project:isolated, change:restored; no active implementation receipt" }];
  assert.ok(connection);
  connection.write(JSON.stringify({ event: "toolsChanged" }) + "\n");
  await changed;
  const refreshed = await client.listTools();
  assert.equal(refreshed.tools.length, 1);
  assert.equal(refreshed.tools[0]?.description, definitions[0]?.description);
  assert.deepEqual(refreshed.tools[0]?.annotations, readDefinition.annotations);
  assert.equal(invocations, 1, "catalog refresh must not replay a denied tool call");
});
