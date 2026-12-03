import assert from "node:assert/strict";
import { afterEach, test, vi } from "vitest";
import { Duplex } from "node:stream";
import { getEventListeners, once } from "node:events";
import { createServer, type Socket } from "node:net";
import { spawn } from "node:child_process";
import { createInterface } from "node:readline";
import { resolve } from "node:path";
import { createMcpBridgeClient } from "../../../apps/desktop/sidecars/mcp/mcp-bridge-client.ts";

type WireMessage = { token: string; id?: string; name?: string; invocationId?: string; cancel?: string; list?: boolean };
const sockets = new Set<SocketFixture>();
afterEach(() => {
  for (const socket of sockets) socket.destroy();
  sockets.clear();
  vi.useRealTimers();
});

class SocketFixture extends Duplex {
  requests: WireMessage[] = [];
  writeFailure: Error | undefined;
  writeThrows: Error | undefined;
  constructor() {
    super();
    sockets.add(this);
  }
  override _read(): void {}
  override _write(chunk: Buffer, _encoding: string, callback: (error?: Error | null) => void): void {
    this.requests.push(JSON.parse(chunk.toString()));
    if (this.writeThrows) throw this.writeThrows;
    callback(this.writeFailure);
  }
  request(index: number): WireMessage & { id: string } {
    const request = this.requests[index];
    assert.ok(request);
    assert.ok(typeof request.id === "string");
    return { ...request, id: request.id };
  }
  reply(index: number, body: object): void {
    this.push(`${JSON.stringify({ id: this.request(index).id, ...body })}\n`);
  }
}

test("responses match request identity and handler failure permits the next call", async () => {
  const socket = new SocketFixture();
  const { invoke } = createMcpBridgeClient(socket, "token", 1000);
  const first = invoke("first", {});
  const second = invoke("second", {});
  const failure = { code: 30503, data: { technicalDetail: "handler panicked", context: { toolName: "first" } }, message: "uncertain" };
  socket.reply(1, { result: "second result" });
  socket.reply(0, { result: failure });
  assert.equal(await second, "second result");
  assert.deepEqual(await first, failure);
  const third = invoke("third", {});
  socket.reply(2, { result: "healthy" });
  assert.equal(await third, "healthy");
  socket.destroy();
});

test("logical invocation identity survives explicit retries while transport ids stay unique", async () => {
  const socket = new SocketFixture();
  const { invoke } = createMcpBridgeClient(socket, "token", 1000);

  const first = invoke("write", { value: "same effect" }, "turn-1_tool-2");
  socket.reply(0, { result: { ok: true } });
  assert.deepEqual(await first, { ok: true });

  const retry = invoke("write", { value: "same effect" }, "turn-1_tool-2");
  socket.reply(1, { result: { ok: true, replay: true } });
  assert.deepEqual(await retry, { ok: true, replay: true });

  const independent = invoke("write", { value: "new effect" });
  socket.reply(2, { result: { ok: true } });
  assert.deepEqual(await independent, { ok: true });

  assert.equal(socket.request(0).invocationId, "turn-1_tool-2");
  assert.equal(socket.request(1).invocationId, "turn-1_tool-2");
  assert.notEqual(socket.request(0).id, socket.request(1).id);
  assert.ok(socket.request(2).invocationId);
  assert.notEqual(socket.request(2).invocationId, socket.request(0).invocationId);
  assert.equal(new Set(socket.requests.map(request => request.id)).size, 3);
  socket.destroy();
});

test("a deadline cancels only its wire request while pending and later calls finish", async () => {
  vi.useFakeTimers();
  const socket = new SocketFixture();
  const firstSignal = new AbortController();
  const secondSignal = new AbortController();
  const { invoke, list } = createMcpBridgeClient(socket, "token", 100);
  const first = assert.rejects(invoke("slow", {}, "slow-effect", firstSignal.signal), /deadline.*unknown/);
  await vi.advanceTimersByTimeAsync(50);
  const second = list(secondSignal.signal);
  await vi.advanceTimersByTimeAsync(50);
  await first;
  assert.deepEqual(socket.requests[2], { token: "token", cancel: socket.request(0).id });
  assert.equal(getEventListeners(firstSignal.signal, "abort").length, 0);
  assert.equal(getEventListeners(secondSignal.signal, "abort").length, 1);
  assert.equal(vi.getTimerCount(), 1);
  assert.equal(socket.destroyed, false);

  socket.reply(0, { result: "late result" });
  socket.reply(1, { result: ["current tool"] });
  assert.deepEqual(await second, ["current tool"]);
  const third = invoke("new", {});
  socket.reply(3, { result: "healthy" });
  assert.equal(await third, "healthy");
  firstSignal.abort();
  await vi.advanceTimersByTimeAsync(1000);
  assert.equal(socket.requests.length, 4, "no replay, duplicate cancel or retry");
  assert.equal(vi.getTimerCount(), 0);
  assert.equal(getEventListeners(secondSignal.signal, "abort").length, 0);
});

for (const kind of ["invoke", "list"] as const) {
  test(`${kind} abort releases only its own timer and listener`, async () => {
    vi.useFakeTimers();
    const socket = new SocketFixture();
    const controller = new AbortController();
    const healthy = new AbortController();
    const client = createMcpBridgeClient(socket, "token", 1000);
    const cancelled = kind === "invoke"
      ? client.invoke("effect", {}, "original-effect", controller.signal)
      : client.list(controller.signal);
    const source = new Error("caller cancelled");
    const rejection = assert.rejects(cancelled, error => {
      assert.ok(error instanceof Error);
      assert.match(error.message, /cancelled.*unknown/);
      assert.equal(error.cause, source);
      return true;
    });
    const second = client.invoke("healthy", {}, "second-effect", healthy.signal);
    assert.equal(getEventListeners(controller.signal, "abort").length, 1);
    controller.abort(source);
    await rejection;
    assert.deepEqual(socket.requests[2], { token: "token", cancel: socket.request(0).id });
    assert.equal(vi.getTimerCount(), 1);
    assert.equal(getEventListeners(controller.signal, "abort").length, 0);
    assert.equal(getEventListeners(healthy.signal, "abort").length, 1);
    socket.reply(0, { result: { committed: true } });
    socket.reply(1, { result: "second" });
    assert.equal(await second, "second");
    const third = client.list();
    socket.reply(3, { result: [] });
    assert.deepEqual(await third, []);
    await vi.advanceTimersByTimeAsync(2000);
    assert.equal(socket.requests.length, 4);
    assert.equal(socket.destroyed, false);
    assert.equal(vi.getTimerCount(), 0);
    assert.equal(getEventListeners(healthy.signal, "abort").length, 0);
  });

  test(`${kind} with a pre-aborted signal never dispatches or sends cancel`, async () => {
    vi.useFakeTimers();
    const socket = new SocketFixture();
    const controller = new AbortController();
    controller.abort();
    const client = createMcpBridgeClient(socket, "token", 1000);
    await assert.rejects(kind === "invoke"
      ? client.invoke("effect", {}, "effect", controller.signal)
      : client.list(controller.signal), /cancelled before dispatch/);
    assert.deepEqual(socket.requests, []);
    assert.equal(vi.getTimerCount(), 0);
    assert.equal(getEventListeners(controller.signal, "abort").length, 0);
    assert.equal(socket.destroyed, false);
    const later = client.list();
    socket.reply(0, { result: [] });
    assert.deepEqual(await later, []);
  });
}

test("completion wins over subsequent cancellation and preserves business timeout facts", async () => {
  vi.useFakeTimers();
  const socket = new SocketFixture();
  const controller = new AbortController();
  const { invoke } = createMcpBridgeClient(socket, "token", 1000);
  const result = invoke("bounded_wait", {}, "wait", controller.signal);
  const body = { isError: false, message: "bounded observation completed", data: { timedOut: true, subtaskStatus: "running" } };
  socket.reply(0, { result: body });
  assert.deepEqual(await result, body);
  assert.equal(getEventListeners(controller.signal, "abort").length, 0);
  assert.equal(vi.getTimerCount(), 0);
  controller.abort();
  await vi.advanceTimersByTimeAsync(2000);
  assert.equal(socket.requests.length, 1);
  assert.equal(socket.destroyed, false);
});

test("a cancel write failure fails the connection and all other pending calls", async () => {
  vi.useFakeTimers();
  const socket = new SocketFixture();
  const controller = new AbortController();
  const other = new AbortController();
  const client = createMcpBridgeClient(socket, "token", 1000);
  const cancelled = assert.rejects(client.invoke("one", {}, "one", controller.signal), /cancelled.*unknown/);
  const source = new Error("cancel write failed");
  const second = assert.rejects(client.list(other.signal), error => {
    assert.ok(error instanceof Error);
    assert.match(error.message, /write failed.*unknown/);
    assert.equal(error.cause, source);
    return true;
  });
  socket.writeFailure = source;
  controller.abort();
  await Promise.all([cancelled, second]);
  await assert.rejects(client.invoke("late", {}), /write failed.*unknown/);
  assert.equal(socket.requests.length, 3);
  assert.equal(socket.destroyed, true);
  assert.equal(getEventListeners(controller.signal, "abort").length, 0);
  assert.equal(getEventListeners(other.signal, "abort").length, 0);
  assert.equal(vi.getTimerCount(), 0);
});

for (const failure of ["close", "end", "error", "malformed", "legacyError", "write", "writeThrow"] as const) {
  test(`${failure} settles pending requests and rejects subsequent dispatch`, async () => {
    vi.useFakeTimers();
    const socket = new SocketFixture();
    if (failure === "write") socket.writeFailure = new Error("injected write failure");
    if (failure === "writeThrow") socket.writeThrows = new Error("injected synchronous write failure");
    const { invoke } = createMcpBridgeClient(socket, "token", 1000);
    const firstSignal = new AbortController();
    const secondSignal = new AbortController();
    const first = assert.rejects(invoke("one", {}, "one", firstSignal.signal), /MCP.*unknown/);
    const second = assert.rejects(invoke("two", {}, "two", secondSignal.signal), /MCP.*unknown/);
    if (failure === "close") socket.destroy();
    if (failure === "end") socket.push(null);
    if (failure === "error") socket.emit("error", new Error("injected transport failure"));
    if (failure === "malformed") socket.push("invalid JSON\n");
    if (failure === "legacyError") socket.reply(0, { error: "old unstructured protocol" });
    await Promise.all([first, second]);
    const count = socket.requests.length;
    await assert.rejects(invoke("late", {}), /MCP.*unknown/);
    assert.equal(socket.requests.length, count);
    assert.equal(socket.destroyed, true);
    assert.equal(getEventListeners(firstSignal.signal, "abort").length, 0);
    assert.equal(getEventListeners(secondSignal.signal, "abort").length, 0);
    assert.equal(vi.getTimerCount(), 0);
  });
}


test("connection error retains its original cause without retrying pending effects", async () => {
  const socket = new SocketFixture();
  const { invoke } = createMcpBridgeClient(socket, "token", 1000);
  const source = Object.assign(new Error("socket reset"), { code: "ECONNRESET" });
  const failure = assert.rejects(invoke("effect", {}, "effect"), error => {
    assert.ok(error instanceof Error);
    assert.equal(error.cause, source);
    return true;
  });
  socket.emit("error", source);
  await failure;
  assert.equal(socket.requests.length, 1);
  assert.equal(socket.request(0).invocationId, "effect");
});

test("the production stdio sidecar forwards SDK cancellation for calls and catalog reads", async () => {
  const backend = createServer();
  const connected: Promise<Socket> = once(backend, "connection").then(([socket]) => socket);
  await once(backend.listen(0, "127.0.0.1"), "listening");
  const address = backend.address();
  assert.ok(address && typeof address !== "string");
  const child = spawn(process.execPath, [
    resolve("apps/desktop/sidecars/mcp/sdable-mcp-host.ts"), `127.0.0.1:${address.port}`, "fixture-token",
  ], { stdio: ["pipe", "pipe", "pipe"] });
  let stderr = "";
  child.stderr.on("data", chunk => { stderr += String(chunk); });
  let socket: Socket | undefined;
  const output = createInterface({ input: child.stdout });
  const responses = output[Symbol.asyncIterator]();
  let input: ReturnType<typeof createInterface> | undefined;
  const send = (message: object) => child.stdin.write(`${JSON.stringify({ jsonrpc: "2.0", ...message })}\n`);
  async function nextMessage(iterator: AsyncIterator<string>) {
    const pending = iterator.next();
    const line = await vi.waitUntil(() => pending, { timeout: 2_000 });
    assert.equal(line.done, false, stderr);
    return JSON.parse(line.value!);
  }
  try {
    send({ id: 1, method: "initialize", params: {
      protocolVersion: "2025-11-25", capabilities: {}, clientInfo: { name: "request-isolation-test", version: "1" },
    } });
    const initialized = await nextMessage(responses);
    assert.equal(initialized.id, 1);
    assert.ok(initialized.result);
    send({ method: "notifications/initialized" });
    socket = await connected;
    input = createInterface({ input: socket });
    const requests = input[Symbol.asyncIterator]();
    assert.deepEqual(await nextMessage(requests), { token: "fixture-token", authenticate: true });
    child.stdin.write("{\n");
    assert.equal((await nextMessage(responses)).error.code, -32700);
    send({ jsonrpc: "1.0", id: 20, method: "tools/call", params: {} });
    const badEnvelope = await nextMessage(responses);
    assert.equal(badEnvelope.id, 20);
    assert.equal(badEnvelope.error.code, -32600);
    send({ id: 21, method: "tools/call", params: {name: 42} });
    const badParams = await nextMessage(responses);
    assert.equal(badParams.id, 21);
    assert.equal(badParams.error.code, -32602);
    send({ id: 2, method: "tools/call", params: { name: "long_call", arguments: { value: "original" } } });
    send({ id: 3, method: "tools/list", params: {} });
    const frames = [await nextMessage(requests), await nextMessage(requests)];
    const longCall = frames.find(frame => frame.name === "long_call");
    const catalog = frames.find(frame => frame.list === true);
    assert.ok(longCall && catalog, JSON.stringify(frames));
    assert.equal(longCall.token, "fixture-token");
    assert.ok(longCall.invocationId);
    send({ method: "notifications/cancelled", params: { requestId: 2 } });
    assert.deepEqual(await nextMessage(requests), { token: "fixture-token", cancel: longCall.id });
    socket.write(`${JSON.stringify({ id: catalog.id, result: [] })}\n`);
    assert.deepEqual(await nextMessage(responses), { jsonrpc: "2.0", id: 3, result: { tools: [] } });

    send({ id: 4, method: "tools/list", params: {} });
    const cancelledCatalog = await nextMessage(requests);
    assert.equal(cancelledCatalog.list, true);
    send({ method: "notifications/cancelled", params: { requestId: 4 } });
    assert.deepEqual(await nextMessage(requests), { token: "fixture-token", cancel: cancelledCatalog.id });
    send({ id: 5, method: "tools/call", params: { name: "healthy", arguments: {} } });
    const healthy = await nextMessage(requests);
    assert.equal(healthy.name, "healthy");
    assert.notEqual(healthy.invocationId, longCall.invocationId);
    socket.write(`${JSON.stringify({ id: longCall.id, result: { isError: false, message: "already accepted" } })}\n`);
    socket.write(`${JSON.stringify({ id: cancelledCatalog.id, result: [] })}\n`);
    const result = { isError: false, message: "healthy result", data: { committed: true } };
    socket.write(`${JSON.stringify({ id: healthy.id, result })}\n`);
    const response = await nextMessage(responses);
    assert.equal(response.id, 5);
    assert.equal(response.result.isError, false);
    assert.deepEqual(response.result.structuredContent, { message: result.message, data: result.data });
    send({ id: 6, method: "tools/call", params: { name: "retired" } });
    const retired = await nextMessage(requests);
    socket.write(`${JSON.stringify({ id: retired.id, error: { code: -32602, message: "Unknown Sdable MCP tool: retired" } })}\n`);
    const rejected = await nextMessage(responses);
    assert.equal(rejected.error.code, -32602);
    assert.match(rejected.error.message, /retired/);
    assert.equal(rejected.result, undefined);
    assert.equal(child.exitCode, null, stderr);
  } finally {
    input?.close();
    output.close();
    socket?.destroy();
    if (child.exitCode === null && child.signalCode === null) {
      const exited = once(child, "exit");
      child.kill();
      await exited;
    }
    await backend[Symbol.asyncDispose]();
  }
}, 10_000);
