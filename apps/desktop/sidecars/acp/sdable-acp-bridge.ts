import { createServer, type ServerResponse } from "node:http";
import { finished } from "node:stream/promises";
import { randomBytes } from "node:crypto";
import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { mkdtemp, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { BoundaryQueue } from "./boundary.ts";
import * as claudeSteering from "./claude-steering.ts";
import { CodexFacts } from "./codex-facts.ts";
import * as codexSteering from "./codex-steering.ts";
import { CLAIM, SUPPLEMENT, FACTS, ITEM, supplementText, turnSupplement, withClaim, type InputClaim } from "./input.ts";
import { mergeClaudeReplay, readClaudeHistory, supportsClaudeBoundaries } from "./claude-history.ts";
import { StructuredTurn } from "./structured-turn.ts";
import { native } from "./codex-native.ts";
import { hook, notifyHook, submitInstructionsHook } from "./native.ts";
import { NotificationHooks, trustNotificationHook } from "./notifications.ts";
import { TURN_INSTRUCTIONS_ERROR, TurnInstructions, UnconfirmedTurnInstructions } from "./turn-instructions.ts";
import { Peer, lines, send, quoteShell, type Wire } from "./wire.ts";
import { cancelTrace } from "./cancel-trace.ts";

async function requireClaudeHookFailurePolicy(): Promise<void> {
  const executable = process.env.CLAUDE_CODE_EXECUTABLE;
  if (!executable) throw new Error("Instruction validation requires a selected Claude Code executable");
  const { stdout } = await promisify(execFile)(executable, ["--version"], { encoding: "utf8", timeout: 3000 });
  const version = /^(\d+)\.(\d+)\.(\d+)(?:\s|$)/.exec(stdout.trim());
  const major = Number(version?.[1]);
  const minor = Number(version?.[2]);
  const patch = Number(version?.[3]);
  if (!(major > 2 || (major === 2 && (minor > 1 || (minor === 1 && patch >= 295))))) {
    throw new Error("Instruction validation requires Claude Code 2.1.295 or later");
  }
}

async function bridge(provider: string, entry: string, instructionAcceptance: boolean): Promise<void> {
  if (!["codex", "claude"].includes(provider) || !entry) throw new Error("Expected managed provider and official ACP entry");
  const schema = process.env.SDABLE_ACP_OUTPUT_SCHEMA;
  delete process.env.SDABLE_ACP_OUTPUT_SCHEMA;
  const structured = schema ? new StructuredTurn(JSON.parse(schema)) : undefined;
  const steering = provider === "codex" ? codexSteering : claudeSteering;
  const queue = new BoundaryQueue(), facts = new CodexFacts(send);
  const replays = new Map<string, Wire[]>(), claims = new Map<string, InputClaim | undefined>();
  const barriers = new Map<string, { id: string; response: ServerResponse; resolve: (accepted: boolean) => void; reject: (error: Error) => void }>();
  const instructions = new TurnInstructions();
  const notifications = new NotificationHooks(send);
  const instructionSessions = new Set<string>();
  const token = randomBytes(32).toString("hex");
  let peer: Peer;
  let boundarySupported = false;
  let instructionsSupported = false;
  let nextBoundary = 0;
  const commit = (session: string, id: string, response: ServerResponse): Promise<boolean> => new Promise((resolve, reject) => {
    const timer = setTimeout(() => { barriers.delete(session); reject(new Error("Host did not commit the Steering boundary")); }, 20_000);
    barriers.set(session, { id, response, resolve: accepted => { clearTimeout(timer); barriers.delete(session); resolve(accepted); }, reject: error => { clearTimeout(timer); barriers.delete(session); reject(error); } });
  });
  const server = createServer(async (request, response) => {
    try {
      if (request.method !== "POST" || request.headers.authorization !== `Bearer ${token}`) { response.writeHead(403).end(); return; }
      let body = "";
      for await (const bytes of request) body += bytes;
      const value: Wire = JSON.parse(body);
      if (request.url === "/structured-output" && provider === "codex" && structured) {
        response.end(JSON.stringify({ schema: structured.codexSchema(value.threadId) }));
        return;
      }
      if (request.url === "/native" && provider === "codex") {
        structured?.observeCodex(value);
        if (value.message?.method === "turn/completed") cancelTrace("nativeTerminalObserved", value.message);
        response.end(JSON.stringify({ reasoning: facts.observe(value) }));
        return;
      }
      if (request.url === "/notifications") {
        response.end(JSON.stringify(await notifications.output(value)));
        return;
      }
      if (request.url === "/turn-instructions") {
        response.end(JSON.stringify(instructions.output(value)));
        return;
      }
      if (request.url !== "/hook") { response.writeHead(404).end(); return; }
      const session = value.session_id;
      const pending = steering.eligible(value) && !barriers.has(session) && queue.take(session);
      if (!pending) { response.end("{}"); return; }
      try {
        const result = await peer.request("_session/steering", pending.params);
        const injected = result.outcome === "injected";
        const boundaryId = injected ? String(++nextBoundary) : undefined;
        const receipt = steering.receipt(result, boundaryId);
        if (!queue.settle(session, pending, receipt) || boundaryId === undefined) {
          response.end("{}");
          return;
        }
        const committed = commit(session, boundaryId, response);
        if (!await committed) throw new Error("Host could not commit the Steering boundary");
        response.end("{}");
      } catch (error) { queue.fail(session, pending, error as Error); throw error; }
    } catch (error) { response.writeHead(500).end(String(error)); }
  });
  await new Promise<void>(resolve => server.listen(0, "127.0.0.1", resolve));
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("Boundary listener has no TCP address");
  const script = fileURLToPath(import.meta.url);
  const environment = { ...process.env, ...(structured && provider === "codex" ? { SDABLE_ACP_STRUCTURED: "1" } : {}), SDABLE_ACP_ENDPOINT: `http://127.0.0.1:${address.port}`, SDABLE_ACP_TOKEN: token, SDABLE_ACP_SIDECAR: script, SDABLE_NODE: process.execPath };
  const command = `${quoteShell(process.execPath)} ${quoteShell(script)} hook`;
  const submitCommand = `${quoteShell(process.execPath)} ${quoteShell(script)} submit-instructions`;
  const notifyCommand = `${quoteShell(process.execPath)} ${quoteShell(script)} notify`;
  const notify = { hooks: [{ type: "command", command: notifyCommand, timeout: 3 }] };
  let directory: string | undefined;
  if (provider === "codex") {
    directory = await mkdtemp(join(tmpdir(), "sdable-acp-"));
    const shim = join(directory, process.platform === "win32" ? "codex.cmd" : "codex");
    await writeFile(shim, process.platform === "win32"
      ? '@"%SDABLE_NODE%" "%SDABLE_ACP_SIDECAR%" native %*\r\n'
      : '#!/bin/sh\nexec "$SDABLE_NODE" "$SDABLE_ACP_SIDECAR" native "$@"\n', { mode: 0o700 });
    const config = JSON.parse(process.env.CODEX_CONFIG ?? "{}");
    const hooks = { ...config.hooks,
      PostToolUse: [...(config.hooks?.PostToolUse ?? []), notify],
      PostModelRequest: [...(config.hooks?.PostModelRequest ?? []), { hooks: [{ type: "command", command, timeout: 30 }] }],
    };
    hooks.UserPromptSubmit = [...(hooks.UserPromptSubmit ?? []), {
      hooks: [{ type: "command", command: submitCommand, timeout: 30, additionalContextLimit: 0 }],
    }];
    Object.assign(environment, { SDABLE_CODEX_PATH: process.env.CODEX_PATH, CODEX_PATH: shim, CODEX_CONFIG: JSON.stringify({ ...config, hooks }) });
  }
  let outputChain = Promise.resolve();
  peer = new Peer(process.execPath, [entry], environment, message => {
    outputChain = outputChain.then(async () => {
      if (message.method === "session/update") {
        const session = message.params.sessionId;
        const replay = replays.get(session);
        if (replay) { replay.push(message.params.update); return; }
        if (provider === "codex") {
          for (const update of facts.project(session, message.params.update)) {
            const claim = update._meta?.[FACTS] === undefined ? claims.get(session) : facts.claimFor(session, update);
            send({ ...message, params: { ...message.params, update: withClaim(update, claim) } });
          }
          return;
        }
        message.params.update = withClaim(message.params.update, claims.get(session));
      }
      if (provider === "claude" && message.method === "_claude/sdkMessage") {
        structured?.observeClaude(message.params);
        const raw = message.params.message;
        if (raw.type === "assistant" && !raw.parent_tool_use_id && raw.message?.id) {
          send({ jsonrpc: "2.0", method: "session/update", params: { sessionId: message.params.sessionId, update: { sessionUpdate: "sdable_item_status", messageId: raw.message.id, _meta: { [ITEM]: "completed", sdable: { itemCompletion: { version: 1, scope: "message" } } } } } });
        }
      }
      send(message);
    }).catch(error => { process.stderr.write(`${String(error)}\n`); peer.close(); });
  });
  async function request(message: Wire): Promise<Wire> {
    const { method, params = {} } = message;
    const session = params.sessionId;
    if (method === "_session/steering") {
      if (!boundarySupported || instructionAcceptance) throw new Error("Native safe boundary capability is unavailable");
      if (provider !== "claude") return queue.enqueue(params).then(result => steering.receipt(result));
      const supplement = turnSupplement(params._meta?.[SUPPLEMENT]);
      if (supplement && supplementText(supplement).trim() && !instructionSessions.has(session)) {
        return steering.receipt({ outcome: "promptRequired", reason: "unsupportedContent" });
      }
      let claim: ReturnType<TurnInstructions["prepareSteering"]> = undefined;
      const queued = queue.enqueue(params, () => {
        claim = instructions.prepareSteering(session, params.prompt ?? [], supplement);
      });
      const steeringClaim = claim;
      if (steeringClaim) void queued.then(
        result => { if (result.outcome !== "injected") instructions.finishSteering(session, steeringClaim); },
        () => instructions.finishSteering(session, steeringClaim),
      );
      return queued.then(result => steering.receipt(result));
    }
    if (method === "_session/steering/commit") {
      const barrier = barriers.get(session);
      if (!barrier || barrier.id !== params.boundaryId) throw new Error("No matching Steering boundary awaits Host commitment");
      const accepted = params.accepted === true;
      if (!accepted && provider === "claude") instructions.clearSteering(session);
      barrier.resolve(accepted);
      if (accepted && provider === "codex") await finished(barrier.response, { cleanup: true });
      return {};
    }
    if (structured && method === "session/new" && provider === "claude") structured.prepareClaude(params);
    let instructionsConfigured = false;
    if (["session/new", "session/load", "session/resume"].includes(method)) {
      instructionSessions.delete(session);
      if (provider === "codex" && (boundarySupported || instructionsSupported)) {
        const list = await peer.request("_codex/hooks/list", { cwd: params.cwd });
        if (instructionsSupported && !instructionAcceptance) await trustNotificationHook(peer, params.cwd, list.hooks ?? [], notifyCommand);
        if (boundarySupported && !instructionAcceptance) {
          const owned = (list.hooks ?? []).filter((h: Wire) => h.command === command || h.hook?.command === command);
          if (owned.length !== 1) throw new Error("The managed synchronous Codex hook is unavailable");
          const trust = await peer.request("_codex/hooks/trust", { cwd: params.cwd, hooks: owned.map((h: Wire) => ({ key: h.key, currentHash: h.currentHash })) });
          if (!trust.trusted) throw new Error("The managed Codex hook could not be trusted");
        }
        if (instructionsSupported) {
          const owned = (list.hooks ?? []).filter((h: Wire) => h.command === submitCommand);
          if (owned.length !== 1 || owned[0].enabled !== true) {
            throw new Error("Native instruction delivery requires the managed Codex submission Hook");
          }
          if (owned[0].trustStatus !== "trusted") {
            const trust = await peer.request("_codex/hooks/trust", { cwd: params.cwd, hooks: owned.map((h: Wire) => ({ key: h.key, currentHash: h.currentHash })) });
            if (!trust.trusted) throw new Error("The managed Codex submission Hook could not be trusted");
          }
          instructionsConfigured = true;
        }
      } else if (provider === "claude" && (boundarySupported || instructionsSupported && method !== "session/resume")) {
        params._meta ??= {}; params._meta.claudeCode ??= {};
        const meta = params._meta.claudeCode;
        if (boundarySupported) meta.emitRawSDKMessages = [...(meta.emitRawSDKMessages ?? []), { type: "assistant" }];
        meta.options ??= {};
        if (typeof meta.options.settings === "string") throw new Error("Managed Hook settings require an object");
        const settings = meta.options.settings ?? {};
        const hooks = { ...settings.hooks };
        if (instructionsSupported && !instructionAcceptance) hooks.PostToolUse = [...(hooks.PostToolUse ?? []), notify];
        if (boundarySupported && !instructionAcceptance) {
          for (const event of ["Stop", "PostToolBatch"]) hooks[event] = [...(hooks[event] ?? []), { hooks: [{ type: "command", command, timeout: 30 }] }];
        }
        if (instructionsSupported && method !== "session/resume") {
          hooks.UserPromptSubmit = [...(hooks.UserPromptSubmit ?? []), {
            hooks: [{
              type: "command", command: process.execPath, args: [script, "submit-instructions"],
              timeout: 30, onFailure: "block",
            }],
          }];
          instructionsConfigured = true;
        }
        meta.options.settings = { ...settings, hooks };
      }
    }
    let instructionPrompt: ReturnType<TurnInstructions["prepare"]>;
    if (method === "session/prompt") {
      structured?.begin(session);
      const supplement = turnSupplement(params._meta?.[SUPPLEMENT]);
      if (supplement) {
        if (!instructionSessions.has(session)) throw new Error("The current Provider Session has no verified native context channel");
        instructionPrompt = instructions.prepare(session, params.prompt ?? [], supplement);
      }
    }
    const prompt = method === "session/prompt" ? queue.begin(session) : undefined;
    const endNotifications = prompt !== undefined ? notifications.begin(session, params._meta) : undefined;
    if (prompt !== undefined) { facts.begin(params, params._meta?.[CLAIM]); claims.set(session, params._meta?.[CLAIM]); }
    if (method === "session/load") replays.set(session, []);
    if (method === "session/close") {
      notifications.end(session);
      instructionSessions.delete(session);
      instructions.cancel(session);
      instructions.clearSteering(session);
      queue.end(session);
      facts.forget(session);
      claims.delete(session);
    }
    try {
      const observe = method === "session/prompt"
        ? (phase: string, response: Wire) => cancelTrace(phase, response, message)
        : undefined;
      const result = await peer.request(method, params, observe);
      await outputChain;
      if (method === "session/new") structured?.opened(result.sessionId);
      if (method === "session/prompt") structured?.finish(provider, result);
      if (instructionPrompt && instructionPrompt.response !== "returned"
        && !(instructionPrompt.cancelled && result.stopReason === "cancelled")) {
        throw new UnconfirmedTurnInstructions("The Provider completed without the managed instruction Hook response");
      }
      if (method === "initialize") {
        const documented = result.protocolVersion === 1
          && result.agentInfo?.version === (provider === "codex" ? "2.6.0" : "0.106.0");
        if (instructionAcceptance) {
          if (!documented) {
            throw new Error("Instruction validation requires the documented ACP v1 connector version");
          }
          if (provider === "claude") await requireClaudeHookFailurePolicy();
          instructionsSupported = true;
        } else {
          instructionsSupported = documented;
        }
        try {
          if (provider === "codex") {
            const listed = await peer.request("_codex/hooks/list", { cwd: process.cwd() });
            boundarySupported = result._meta?.steering?.supported === true &&
              (listed.hooks ?? []).filter((h: Wire) => h.command === command || h.hook?.command === command).length === 1;
          } else boundarySupported = result._meta?.steering?.supported === true && await supportsClaudeBoundaries(entry);
        } catch (error) { process.stderr.write(`Native boundary capability unavailable: ${String(error)}\n`); }
        result._meta = { ...result._meta,
          steering: { supported: boundarySupported && !instructionAcceptance, contractVersion: 1, hostOwnedIdle: true, boundary: steering.boundary },
        };
        result.agentCapabilities ??= {};
        result.agentCapabilities._meta = { ...result.agentCapabilities._meta,
          ...(provider === "codex" ? { [FACTS]: { version: 1 } } : {}),
        };
      }
      if (method === "session/load") {
        let updates = replays.get(session)!;
        if (provider === "claude" && boundarySupported) updates = mergeClaudeReplay(updates, await readClaudeHistory(entry, session));
        else if (provider === "codex") updates = updates.flatMap(update => facts.project(session, update));
        for (const update of updates) {
          const claim = provider === "codex" ? facts.claimFor(session, update) : undefined;
          send({ jsonrpc: "2.0", method: "session/update", params: { sessionId: session, update: withClaim(update, claim) } });
        }
      }
      if (instructionsConfigured) {
        const opened = method === "session/new" ? result.sessionId : session;
        if (typeof opened === "string") instructionSessions.add(opened);
      }
      return result;
    } catch (error) {
      if (instructionPrompt && !(error instanceof UnconfirmedTurnInstructions)) {
        throw new UnconfirmedTurnInstructions(String(error), { cause: error });
      }
      throw error;
    } finally {
      endNotifications?.();
      if (instructionPrompt) instructions.finish(session, instructionPrompt);
      if (method === "session/prompt") instructions.clearSteering(session);
      if (method === "session/load") replays.delete(session);
      if (prompt !== undefined && queue.end(session, prompt)) {
        facts.end(session);
        claims.delete(session);
      }
    }
  }
  lines(process.stdin, message => {
    if (!message.method) { if (!notifications.resolve(message)) peer.write(message); return; }
    if (message.id === undefined) {
      if (message.method === "session/cancel") {
        notifications.end(message.params.sessionId);
        instructions.cancel(message.params.sessionId);
        queue.end(message.params.sessionId);
      }
      peer.write(message);
      if (message.method === "$/cancel_request" || message.method === "session/cancel") {
        cancelTrace(message.method === "session/cancel" ? "connectorSessionCancelSent" : "connectorRequestCancelSent", message);
      }
      return;
    }
    const respond = (body: Wire) => {
      const response = { jsonrpc: "2.0", id: message.id, ...body };
      send(response);
      if (message.method === "session/prompt") cancelTrace("bridgeResponseWritten", response, message);
    };
    void request(message).then(result => respond({ result }), error => respond({ error: {
      code: -32603,
      message: String(error),
      ...(error instanceof UnconfirmedTurnInstructions
        ? { data: { [TURN_INSTRUCTIONS_ERROR]: { version: 1, outcome: "unknown" } } }
        : {}),
    } }));
  });
  let closing = false;
  const close = async () => {
    if (closing) return; closing = true; queue.close();
    for (const barrier of barriers.values()) barrier.reject(new Error("ACP connection closed"));
    peer.close(); server.close(); server.closeAllConnections();
    if (directory) await rm(directory, { recursive: true, force: true });
  };
  process.stdin.on("end", () => void close());
  process.on("SIGTERM", () => void close());
  peer.child.on("exit", () => { const unexpected = !closing; void close().then(() => { if (unexpected) process.exitCode = 1; }); });
}
const mode = process.argv[2];
if (mode === "hook") await hook();
else if (mode === "notify") await notifyHook();
else if (mode === "submit-instructions") await submitInstructionsHook();
else if (mode === "native") native();
else {
  const instructionAcceptance = process.argv[3] === "--validate-turn-instructions";
  await bridge(mode!, process.argv[instructionAcceptance ? 4 : 3]!, instructionAcceptance);
}
