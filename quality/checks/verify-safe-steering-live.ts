import type { Wire } from "../../apps/desktop/sidecars/acp/wire.ts";
import { randomUUID } from "node:crypto";
import { CLAIM, FACTS, SUPPLEMENT } from "../../apps/desktop/sidecars/acp/input.ts";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { createInterface } from "node:readline";
import { mkdtemp, mkdir, copyFile, rm, writeFile } from "node:fs/promises";
import { tmpdir, homedir } from "node:os";
import { join, resolve } from "node:path";
import assert from "node:assert/strict";
const [provider, entry, nativePath, mode = "text"] = process.argv.slice(2);
if (!provider || !entry) throw new Error("Usage: verify-safe-steering-live.ts codex|claude official-entry native-executable text|tool|image|image-only");
if (!["text", "tool", "image", "image-only"].includes(mode)) throw new Error("Expected text, tool, image or image-only verification mode");
const directory = await mkdtemp(join(tmpdir(), "sdable-safe-steering-"));
const environment = { ...process.env };
let profile: string | undefined;
if (provider === "codex") {
  profile = join(directory, "profile"); await mkdir(profile, { mode: 0o700 });
  await copyFile(join(homedir(), ".codex/auth.json"), join(profile, "auth.json"));
  Object.assign(environment, { CODEX_HOME: profile, CODEX_PATH: nativePath, NO_BROWSER: "1", CODEX_ACP_PROMPT_SUGGESTIONS: "false", INITIAL_AGENT_MODE: "read-only", CODEX_CONFIG: JSON.stringify({ model: "gpt-6.1-sol", model_reasoning_effort: "low" }) });
} else if (nativePath && nativePath !== "sdk") environment.CLAUDE_CODE_EXECUTABLE = nativePath;
const adapter = process.env.SDABLE_TEST_ACP_ADAPTER ?? resolve("apps/desktop/.runtime/sdable-acp-bridge.mjs");
const contextMarker = randomUUID();
const steerText = "New human instruction: Reply exactly STEER_ACCEPTED and finish. Use no more tools.";
const nextText = "Reply exactly NEXT_TURN_ACCEPTED. Use no tools.";
const quadrantImage = "iVBORw0KGgoAAAANSUhEUgAAAEAAAABACAIAAAAlC+aJAAAAbUlEQVR4nO3PwQkAUQhDQftv2q3hH9wQGHhnzczOnHZ7/YfyCwDKyy8AKC+/AKC8/AKA8vILAMrLLwAoL78AoLz8AoDy8gsAyssvACjv/sHxh905DQAAAAAAAAAAAAAAAAAAAAAAAAAAAADguQ/7Be0ehXGAqQAAAABJRU5ErkJggg==";
const steerMarker = randomUUID();
const steerSupplement = mode === "image" || mode === "tool"
  ? { [SUPPLEMENT]: { version: 1, instructions: "Begin your reply by copying steerMarker from the supplied context.", context: { steerMarker } } }
  : {};
const steerBlocks = mode === "image"
  ? [
      { type: "text", text: "BEFORE_IMAGE" },
      { type: "image", data: quadrantImage, mimeType: "image/png" },
      { type: "text", text: "AFTER_IMAGE. The attached image has four solid colored quadrants. Reply exactly: QUADRANTS topLeft=<one word> topRight=<one word> bottomLeft=<one word> bottomRight=<one word>. Then repeat the marker words before and after the image in order. End with STEER_ACCEPTED." },
    ]
  : mode === "image-only"
    ? [{ type: "image", data: quadrantImage, mimeType: "image/png" }]
    : [{ type: "text", text: steerText }];
function input(id: string, text: string, meta: Wire, blocks: Wire[] = [{ type: "text", text }]) {
  return {
    prompt: blocks,
    _meta: {
      [CLAIM]: { version: 1, sessionId: "test-core-session", turnId: id, userEventId: `user:${id}`,
        display: { kind: "userMessage", source: "composer", displayText: null, imageCount: blocks.filter((block: Wire) => block.type === "image").length } },
      ...meta,
    },
  };
}
const journal: Wire[] = [], live: Wire[] = [], cold: Wire[] = [];
let count = 0, queued = false;
let session: string | undefined, steering: Promise<void> | undefined;
let client: ReturnType<typeof connect> | undefined, reader: ReturnType<typeof connect> | undefined;
function connect(updates: Wire[], notify?: (update: Wire) => void) {
  const child = spawn(process.execPath, [adapter, provider!, entry!], { cwd: directory, env: environment, stdio: ["pipe", "pipe", "pipe"] });
  let stderr = "";
  child.stderr.on("data", bytes => { stderr += bytes; });
  const pending = new Map<number, { resolve: (value: Wire) => void; reject: (error: Error) => void }>();
  createInterface({ input: child.stdout }).on("line", line => {
    const message = JSON.parse(line);
    if (!message.method && pending.has(message.id)) {
      const waiter = pending.get(message.id)!; pending.delete(message.id);
      message.error ? waiter.reject(new Error(JSON.stringify(message.error))) : waiter.resolve(message.result);
    } else if (message.method === "session/update") { updates.push(message.params.update); notify?.(message.params.update); }
    else if (message.method === "_claude/sdkMessage" && message.params.message.type === "result") journal.push({ sdkResult: message.params.message.subtype });
    else if (message.id !== undefined) child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id: message.id, error: { code: -32601, message: "Synthetic test uses no client tools" } }) + "\n");
  });
  child.on("exit", code => { for (const waiter of pending.values()) waiter.reject(new Error(`ACP exit ${code}`)); });
  const request = (method: string, params: Wire): Promise<Wire> => new Promise((resolve, reject) => {
    const id = ++count; pending.set(id, { resolve, reject }); child.stdin.write(JSON.stringify({ jsonrpc: "2.0", id, method, params }) + "\n");
  });
  return { request, close: async () => { if (child.exitCode === null && child.signalCode === null) { const exited = once(child, "exit"); child.stdin.end(); await exited; } await writeFile(join(directory, `stderr-${count}.log`), stderr); }, child };
}
const text = (updates: Wire[]) => updates.filter(u => u.sessionUpdate === "agent_message_chunk" && u.content?.type === "text").map(u => u.content.text).join("");
const timer = setTimeout(() => { client?.child.kill(); reader?.child.kill(); }, 180_000);
try {
  client = connect(live, update => {
    const ready = mode === "tool" ? update.sessionUpdate === "tool_call" : text(live).length >= 50;
    if (!queued && session && ready) {
      queued = true; journal.push({ queuedAtChars: text(live).length });
      steering = client!.request("_session/steering", { sessionId: session, ...input("steered-input", steerText, { steering: { idleBehavior: "promptRequired" }, ...steerSupplement }, steerBlocks) }).then(async result => {
        journal.push({ steering: result, atChars: text(live).length });
        assert.equal(result.outcome, "injected");
        assert.equal(typeof result.boundaryId, "string");
        await assert.rejects(client!.request("_session/steering/commit", { sessionId: session, boundaryId: `stale-${result.boundaryId}`, accepted: true }), /No matching Steering boundary/);
        await client!.request("_session/steering/commit", { sessionId: session, boundaryId: result.boundaryId, accepted: true });
      });
    }
  });
  const initialize = { protocolVersion: 1, clientInfo: { name: "sdable-safe-steering-verification", version: "1" }, clientCapabilities: {} };
  const info = await client.request("initialize", initialize); journal.push({ agent: info.agentInfo, steering: info._meta?.steering, history: info.agentCapabilities?._meta?.["sdable.com/history-read"] ?? null });
  assert.equal(info._meta?.steering?.contractVersion, 1);
  assert.equal(info._meta?.steering?.supported, true);
  assert.equal(info._meta?.[SUPPLEMENT]?.supported, true);
  const created = await client.request("session/new", { cwd: directory, mcpServers: [], ...(provider === "claude" ? { _meta: { claudeCode: { emitRawSDKMessages: [{ type: "result" }], options: { model: "sonnet", tools: mode === "tool" ? ["Bash"] : [], allowedTools: mode === "tool" ? ["Bash"] : [] } } } } : {}) });
  session = created.sessionId;
  const prompt = mode === "tool" ? "Write BEFORE_TOOL, use your built-in shell tool to run sleep 3 (no files), then say DONE unless a later instruction arrives."
    : mode === "image-only" ? "Write 8 numbered short arithmetic facts, one sentence per line, beginning BEFORE_STEER. If a later message contains only an image, reply exactly: QUADRANTS topLeft=<one word> topRight=<one word> bottomLeft=<one word> bottomRight=<one word>. End with STEER_ACCEPTED. Use no tools."
    : "Write 8 numbered short arithmetic facts, one sentence per line, beginning BEFORE_STEER. Use no tools. Follow later human instructions.";
  await client.request("session/prompt", { sessionId: session, ...input("initial-input", prompt, { [FACTS]: { version: 1, requestId: "initial-input" }, [SUPPLEMENT]: { version: 1, instructions: "Begin your reply by copying verificationMarker from the supplied context.", context: { schemaVersion: 1, verificationMarker: contextMarker } } }) });
  await steering; assert(queued, "The test must actually steer during generation/tool execution");
  assert(text(live).includes(contextMarker), "The real Provider must read its Turn context");
  const idle = await client.request("_session/steering", { sessionId: session, ...input("idle-input", nextText, { steering: { idleBehavior: "promptRequired" } }) });
  assert.deepEqual(idle, { outcome: "promptRequired", reason: "noRunningTurn" });
  if (provider === "claude") journal.push({ sdkResults: journal.filter(item => item.sdkResult).length });
  if (mode === "image" || mode === "image-only") {
    const lower = text(live).toLowerCase();
    for (const color of ["red", "green", "blue", "yellow"]) assert(lower.includes(color), `The same Turn must read the steered image (${color})`);
    if (mode === "image") {
      const before = text(live).indexOf("BEFORE_IMAGE"), after = text(live).indexOf("AFTER_IMAGE");
      assert(before >= 0 && after > before, "The same Turn must preserve the steered text order around the image");
    }
  }
  if (mode === "image" || mode === "tool") {
    assert(text(live).includes(steerMarker), `The steered input's required instruction must apply at the ${mode} boundary`);
  }
  await client.close(); client = undefined;
  reader = connect(cold); await reader.request("initialize", initialize);
  await reader.request("session/load", { sessionId: session, cwd: directory, mcpServers: [] });
  assert.equal(text(cold), text(live), "Cold replay must retain every displayed assistant byte");
  assert(text(cold).includes("STEER_ACCEPTED"), "The same Turn must process Steering");
  const inputs = cold.filter(u => u.sessionUpdate === "user_message_chunk");
  assert.equal(inputs.filter(u => u.content?.text === steerText).length, mode === "image" || mode === "image-only" ? 0 : 1);
  if (mode === "image" || mode === "image-only") {
    assert.equal(inputs.filter(u => u.content?.type === "image").length, 1, "Cold replay must show the steered image once");
  }
  if (mode === "image") {
    assert.equal(inputs.filter(u => u.content?.text === "BEFORE_IMAGE").length, 1);
    assert.equal(inputs.filter(u => u.content?.text === "AFTER_IMAGE. The attached image has four solid colored quadrants. Reply exactly: QUADRANTS topLeft=<one word> topRight=<one word> bottomLeft=<one word> bottomRight=<one word>. Then repeat the marker words before and after the image in order. End with STEER_ACCEPTED.").length, 1);
  }
  const reply = cold.filter(u => ["agent_message_chunk", "tool_call"].includes(u.sessionUpdate));
  assert(reply.length && live.filter(u => u.sessionUpdate === "agent_message_chunk").every(u => u._meta?.[CLAIM]?.turnId === "initial-input"), "Live output must preserve its initial Core input association");
  let nextTurnVerified = false;
  if (provider === "codex") {
    const previous = new Set(reply.map(u => u._meta?.["sdable.com/native-facts"]?.turn.id));
    assert.equal(previous.size, 1);
    assert(!inputs.some(u => u.content?.text === nextText));
    const replayUpdates = cold.length;
    await reader.request("session/prompt", { sessionId: session, ...input("idle-input", nextText, { [FACTS]: { version: 1, requestId: "idle-input" } }) });
    const nextReply = cold.splice(replayUpdates);
    assert(text(nextReply).includes("NEXT_TURN_ACCEPTED"));
    const nextTurns = new Set(nextReply.filter(u => u.sessionUpdate === "agent_message_chunk").map(u => u._meta?.["sdable.com/native-facts"]?.turn.id));
    assert.equal(nextTurns.size, 1);
    const [next] = nextTurns;
    assert(next && !previous.has(next), "The same unconsumed input must run in a distinct native Turn");
    nextTurnVerified = true;
  }
  const report = { provider, mode, session, contextMarker, exactTextMatch: true, nextTurnVerified, liveChars: text(live).length, coldChars: text(cold).length, journal, live, cold };
  await writeFile(join(directory, "report.json"), JSON.stringify(report, null, 2));
  console.log(JSON.stringify({ provider, mode, session, contextMarker, exactTextMatch: true, nextTurnVerified, chars: text(live).length, evidence: join(directory, "report.json") }));
} catch (error) {
  await writeFile(join(directory, "failure.json"), JSON.stringify({ error: String(error), session, journal, live, cold }, null, 2));
  console.error(`${error}\nEvidence: ${directory}`); process.exitCode = 1;
} finally {
  clearTimeout(timer); await client?.close(); await reader?.close();
  if (profile) await rm(join(profile, "auth.json"), { force: true });
}
