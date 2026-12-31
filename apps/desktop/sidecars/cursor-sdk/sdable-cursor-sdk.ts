import { createInterface } from "node:readline";
import { mkdir, readFile, rename, writeFile } from "node:fs/promises";
import { homedir } from "node:os";
import { dirname, join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

type Json = Record<string, unknown>;

const scriptPath = fileURLToPath(import.meta.url);
const scriptDirectory = dirname(scriptPath);
const sdkRoot =
  process.env.SDABLE_CURSOR_SDK_ROOT ??
  join(scriptDirectory, "cursor-sdk", "node_modules", "@cursor", "sdk");
const stateRoot =
  process.env.SDABLE_CURSOR_SDK_STATE_ROOT ?? join(homedir(), ".sdable", "cursor-sdk");

interface SdkModule {
  Agent: {
    create(options: Json): Promise<SdkAgent>;
    resume(agentId: string, options: Json): Promise<SdkAgent>;
  };
  Cursor: {
    auth: { status(): Promise<Json>; login(options?: Json): Promise<Json> };
    models: { list(): Promise<unknown[]> };
  };
  JsonlLocalAgentStore: new (root: string) => SdkStore;
}

export interface SdkStore {
  runEvents: {
    list(input: { runId: string; afterOffset?: string | null; limit?: number }): Promise<{
      items: SdkRunEvent[];
      nextOffset?: string;
    }>;
  };
}

export interface SdkRunEvent {
  runId: string;
  seq: number;
  offset: string;
  eventType: string;
  payload: unknown;
}

interface SdkRun {
  id: string;
  steer?(text: string): Promise<unknown>;
  cancel(): Promise<void>;
  wait(): Promise<Json>;
}

interface SdkAgent {
  agentId: string;
  send(message: unknown, options?: Json): Promise<SdkRun>;
  close(): void;
}

let sdkPromise: Promise<SdkModule> | null = null;

async function loadSdk(): Promise<SdkModule> {
  if (sdkPromise === null) {
    sdkPromise = import(pathToFileURL(join(sdkRoot, "dist/esm/index.js")).href).then(
      value => value as SdkModule,
    );
  }
  return sdkPromise;
}

function failure(error: unknown): string {
  if (error instanceof Error) return error.message;
  return String(error);
}

async function sdkVersion(): Promise<string> {
  const manifest = JSON.parse(await readFile(join(sdkRoot, "package.json"), "utf8")) as Json;
  const version = manifest.version;
  if (typeof version !== "string" || version.trim().length === 0) {
    throw new Error("Cursor SDK package omitted its version");
  }
  return version;
}

async function authStatus(): Promise<Json> {
  const { Cursor } = await loadSdk();
  const status = await Cursor.auth.status();
  if (status.status === "logged-in") {
    return {
      isAuthenticated: true,
      status: "logged-in",
      userInfo: typeof status.email === "string" ? { email: status.email } : {},
    };
  }
  return { isAuthenticated: false, status: "logged-out", userInfo: {} };
}

function writeJson(value: unknown): void {
  process.stdout.write(`${JSON.stringify(value)}\n`);
}

function writeLine(value: unknown): void {
  process.stdout.write(`${JSON.stringify(value)}\n`);
}

/** Resolve the SDK selection for a catalog model and this turn's declared dimensions. */
export function resolveModelSelection(catalog: unknown[], input: Json): Json {
  const modelId = typeof input.model === "string" ? input.model : "";
  const model = catalog.find(
    (candidate): candidate is Json =>
      typeof candidate === "object" &&
      candidate !== null &&
      (candidate as Json).id === modelId,
  );
  if (!model) {
    throw new Error(`Cursor SDK catalog does not contain model ${modelId || "<empty>"}`);
  }
  const parameters = Array.isArray(model.parameters) ? (model.parameters as Json[]) : [];
  const params: Array<{ id: string; value: string }> = [];
  for (const [dimension, value] of [
    ["reasoning", input.reasoningEffort],
    ["speed", input.serviceTier],
  ] as const) {
    if (typeof value !== "string" || value.length === 0) continue;
    const parameter = parameters.find(candidate => parameterDimension(candidate) === dimension);
    if (!parameter || typeof parameter.id !== "string") {
      throw new Error(`Selected Cursor model does not declare a ${dimension} parameter`);
    }
    const values = Array.isArray(parameter.values) ? (parameter.values as Json[]) : [];
    if (!values.some(candidate => candidate.value === value)) {
      throw new Error(`Selected Cursor model does not support ${dimension} value ${value}`);
    }
    params.push({ id: parameter.id, value });
  }
  return { id: modelId, params };
}

export function parameterDimension(parameter: Json): "reasoning" | "speed" | "other" {
  const id = `${parameter.id ?? ""} ${parameter.displayName ?? ""}`.toLowerCase();
  if (/reason|effort|thinking/.test(id)) return "reasoning";
  if (/speed|tier|fast|prio/.test(id)) return "speed";
  return "other";
}

let catalogCache: { at: number; models: Json[] } | undefined;

async function listSdkModels(force = false): Promise<Json[]> {
  if (!force && catalogCache !== undefined && Date.now() - catalogCache.at < 5 * 60_000) {
    return catalogCache.models;
  }
  const { Cursor } = await loadSdk();
  const models = (await Cursor.models.list()) as Json[];
  catalogCache = { at: Date.now(), models };
  return models;
}

interface PendingRequest {
  resolve(value: Json): void;
  reject(error: Error): void;
}

export interface Session {
  agent: SdkAgent;
  store: SdkStore;
  run?: SdkRun | undefined;
  runId?: string | undefined;
  attributed: Set<number>;
  initialPending: boolean;
  initialSeq?: number | undefined;
  steerClaims: Array<{
    runId?: string;
    text: string;
    afterSeq: number | null;
    settle(outcome: Json): void;
    fail(error: Error): void;
  }>;
}

const sessions = new Map<string, Session>();

function userEvents(events: SdkRunEvent[]): SdkRunEvent[] {
  return events.filter(event => {
    const payload = event.payload as Json | undefined;
    const message = payload?.message as Json | undefined;
    return payload?.type === "sdk_message" && message?.type === "user";
  });
}

function eventText(event: SdkRunEvent): string | undefined {
  const payload = event.payload as Json | undefined;
  const message = payload?.message as Json | undefined;
  const body = message?.message as Json | undefined;
  const content = Array.isArray(body?.content) ? (body.content as Json[]) : [];
  return content
    .map(part => (typeof part.text === "string" ? part.text : ""))
    .join("");
}

async function allRunEvents(session: Session, runId: string): Promise<SdkRunEvent[]> {
  const events: SdkRunEvent[] = [];
  let afterOffset: string | null = null;
  do {
    const page = await session.store.runEvents.list({
      runId,
      afterOffset,
      limit: 1000,
    });
    events.push(...page.items);
    afterOffset = page.nextOffset ?? null;
  } while (afterOffset !== null);
  return events;
}

async function latestSeq(session: Session, runId: string): Promise<number | null> {
  const events = await allRunEvents(session, runId);
  return events.length === 0 ? null : events[events.length - 1]!.seq;
}


interface SteerClaimRecord {
  text: string;
  runId: string;
  afterSeq: number | null;
  status: "sent" | "reverted" | "delivered" | "queued";
  queuedRunId?: string | null;
  seq?: number;
  offset?: string;
}

const claimPath = join(stateRoot, "steer-claims.json");
let claims: Record<string, SteerClaimRecord> | undefined;
let claimWrite: Promise<void> = Promise.resolve();

async function loadClaims(): Promise<Record<string, SteerClaimRecord>> {
  if (claims !== undefined) return claims;
  try {
    claims = JSON.parse(await readFile(claimPath, "utf8")) as Record<string, SteerClaimRecord>;
  } catch {
    claims = {};
  }
  return claims;
}

function persistClaims(): Promise<void> {
  const value = claims ?? {};
  claimWrite = claimWrite.then(async () => {
    await mkdir(stateRoot, { recursive: true });
    const temporary = `${claimPath}.${process.pid}.tmp`;
    await writeFile(temporary, `${JSON.stringify(value)}
`);
    await rename(temporary, claimPath);
  });
  return claimWrite;
}

export async function findPersistentPosition(
  session: Session,
  runId: string,
  text: string,
  afterSeq: number | null,
): Promise<{ seq: number; offset: string } | undefined> {
  const events = userEvents(await allRunEvents(session, runId)).filter(
    event => !session.attributed.has(event.seq),
  );
  if (session.initialPending && events.length > 0) {
    const initial = events[0]!;
    session.initialPending = false;
    session.initialSeq = initial.seq;
    session.attributed.add(initial.seq);
  }
  const threshold = Math.max(afterSeq ?? -1, session.initialSeq ?? -1);
  const event = events.find(
    candidate => candidate.seq > threshold && eventText(candidate) === text,
  );
  if (event === undefined) return undefined;
  session.attributed.add(event.seq);
  return { seq: event.seq, offset: event.offset };
}

/**
 * Attribute persistent user events to claims strictly after each claim's cursor.
 * The first user event of a turn is the initial input and is never a steer target.
 */
export async function correlate(session: Session, runId: string): Promise<void> {
  const attributed = session.attributed;
  const events = userEvents(await allRunEvents(session, runId)).filter(
    event => !session.attributed.has(event.seq),
  );
  if (session.attributed !== attributed || (session.runId && session.runId !== runId)) return;
  for (const event of events) {
    if (session.initialPending) {
      session.initialPending = false;
      session.initialSeq = event.seq;
      session.attributed.add(event.seq);
      continue;
    }
    const text = eventText(event);
    const threshold = session.initialSeq ?? -1;
    const claim = session.steerClaims.find(
      candidate =>
        (candidate.runId === undefined || candidate.runId === runId) &&
        candidate.text === text &&
        event.seq > (candidate.afterSeq ?? threshold),
    );
    if (!claim) continue;
    session.attributed.add(event.seq);
    session.steerClaims.splice(session.steerClaims.indexOf(claim), 1);
    claim.settle({ outcome: "complete_delivered", runId, seq: event.seq, offset: event.offset });
  }
}

function emit(event: string, payload: Json): void {
  writeLine({ event, ...payload });
}

async function handleUpdate(sessionId: string, runId: string, update: Json): Promise<void> {
  const session = sessions.get(sessionId);
  if (!session) return;
  switch (update.type) {
    case "text-delta":
      if (typeof update.text === "string") emit("delta", { sessionId, runId, text: update.text });
      return;
    case "thinking-delta":
      if (typeof update.text === "string") emit("thinking", { sessionId, runId, text: update.text });
      return;
    case "thinking-completed":
      emit("thinking-completed", { sessionId, runId, durationMs: update.thinkingDurationMs });
      return;
    case "tool-call-started":
    case "partial-tool-call":
    case "tool-call-completed":
      emit("tool", {
        sessionId,
        runId,
        callId: update.callId,
        modelCallId: update.modelCallId,
        toolCall: update.toolCall,
        status:
          update.type === "tool-call-completed"
            ? "completed"
            : update.type === "tool-call-started"
              ? "running"
              : "partial",
      });
      return;
    case "user-message-appended":
      await correlate(session, runId);
      return;
    case "turn-ended":
      emit("usage", { sessionId, runId, usage: update.usage });
      return;
    default:
      return;
  }
}

function mcpServers(mcp: unknown): Record<string, unknown> | undefined {
  if (!mcp || typeof mcp !== "object") return undefined;
  const { command, args } = mcp as Json;
  if (typeof command !== "string" || command.length === 0) return undefined;
  const env = Object.fromEntries(
    Object.entries(process.env).filter(
      (entry): entry is [string, string] => typeof entry[1] === "string",
    ),
  );
  return {
    sdable: {
      type: "stdio",
      command,
      args: Array.isArray(args) ? args.map(value => String(value)) : [],
      env,
      skills: "auto",
    },
  };
}

async function createOrResumeAgent(params: Json): Promise<Json> {
  const sessionId = String(params.sessionId ?? "");
  if (sessionId.length === 0) throw new Error("Cursor SDK agent request omitted its Session");
  const { Agent, JsonlLocalAgentStore } = await loadSdk();
  const permissionMode = String(params.permissionMode ?? "");
  if (permissionMode !== "fullAccess") {
    throw new Error(
      permissionMode === "approveForMe"
        ? "Cursor SDK has no verified automatic reviewer for this run"
        : "Cursor SDK has no interactive approval contract for this run",
    );
  }
  const models = await listSdkModels();
  const model = resolveModelSelection(models, params);
  const store = new JsonlLocalAgentStore(stateRoot);
  await mkdir(stateRoot, { recursive: true });
  const mcp = mcpServers(params.mcp);
  const options: Json = {
    model,
    mode: "agent",
    ...(mcp === undefined ? {} : { mcpServers: mcp }),
    local: {
      cwd: String(params.cwd ?? ""),
      store,
      autoReview: false,
      sandboxOptions: { enabled: false },
      enableAgentRetries: true,
    },
  };
  const existingAgentId = typeof params.agentId === "string" ? params.agentId : "";
  const agent =
    existingAgentId.length > 0
      ? await Agent.resume(existingAgentId, options)
      : await Agent.create(options);
  sessions.set(sessionId, {
    agent,
    store,
    attributed: new Set<number>(),
    initialPending: true,
    steerClaims: [],
  });
  return { agentId: agent.agentId };
}

class BeforeSend extends Error {}

async function sendTurn(params: Json): Promise<Json> {
  const sessionId = String(params.sessionId ?? "");
  const session = sessions.get(sessionId);
  if (!session) throw new BeforeSend("Cursor SDK Session is not prepared");
  if (session.run) throw new BeforeSend("Cursor SDK Session already has an active run");
  let model: Json;
  try {
    model = resolveModelSelection(await listSdkModels(), params);
  } catch (error) {
    throw new BeforeSend(failure(error));
  }
  const images = Array.isArray(params.images) ? (params.images as Json[]) : [];
  const message: Json =
    images.length === 0
      ? { text: String(params.text ?? "") }
      : {
          text: String(params.text ?? ""),
          images: images.map(image => ({
            data: String(image.data ?? ""),
            mimeType: String(image.mimeType ?? "image/png"),
          })),
        };
  session.initialPending = true;
  session.attributed = new Set<number>();
  const early: Json[] = [];
  let observedRunId: string | undefined;
  const forward = (runId: string, update: Json) => {
    if (sessions.get(sessionId) !== session || session.runId !== runId) return;
    void handleUpdate(sessionId, runId, update).catch(error => {
      emit("diagnostic", { sessionId, runId, message: failure(error) });
    });
  };
  const mcp = mcpServers(params.mcp);
  const run = await session.agent.send(message, {
    model,
    ...(params.outputSchema ? { outputSchema: params.outputSchema } : {}),
    ...(mcp === undefined ? {} : { mcpServers: mcp }),
    onDelta: ({ update }: { update: Json }) => {
      if (observedRunId === undefined) early.push(update);
      else forward(observedRunId, update);
    },
  });
  observedRunId = run.id;
  session.run = run;
  session.runId = run.id;
  for (const update of early.splice(0)) forward(run.id, update);
  void (async () => {
    try {
      const result = await run.wait();
      const status = typeof result.status === "string" ? result.status : "error";
      if (status === "error") {
        const error = result.error as Json | undefined;
        emit("turn-failed", {
          sessionId,
          runId: run.id,
          message:
            typeof error?.message === "string" ? error.message : "Cursor SDK run failed",
          code: typeof error?.code === "string" ? error.code : null,
        });
      } else if (status === "cancelled") {
        emit("turn-cancelled", { sessionId, runId: run.id, result: result.result ?? "" });
      } else {
        emit("turn-completed", {
          sessionId,
          runId: run.id,
          text: typeof result.result === "string" ? result.result : "",
          ...(params.outputSchema ? { structuredOutput: result.structuredOutput } : {}),
          durationMs: typeof result.durationMs === "number" ? result.durationMs : null,
          usage: result.usage ?? null,
        });
      }
    } catch (error) {
      emit("turn-failed", { sessionId, runId: run.id, message: failure(error), code: null });
    } finally {
      if (session.run === run) {
        session.run = undefined;
        session.runId = undefined;
      }
    }
  })();
  return { accepted: true, runId: run.id };
}

async function steer(params: Json): Promise<Json> {
  const sessionId = String(params.sessionId ?? "");
  const session = sessions.get(sessionId);
  if (!session) throw new Error("Cursor SDK Session is not prepared");
  const text = String(params.text ?? "");
  if (text.trim().length === 0) throw new Error("Cursor SDK steering input is empty");
  const claimId = typeof params.claimId === "string" ? params.claimId : "";
  const records = await loadClaims();
  if (claimId.length > 0) {
    const record = records[claimId];
    if (record && (record.text !== text || (params.runId !== undefined && record.runId !== params.runId))) {
      return { outcome: "unknown", runId: record.runId };
    }
    if (record?.status === "queued") return { outcome: "queued", runId: record.queuedRunId };
    if (record?.status === "delivered" && record.seq !== undefined) {
      return {
        outcome: "complete_delivered",
        runId: record.runId,
        seq: record.seq,
        offset: record.offset,
      };
    }
    if (record?.status === "reverted") {
      return { outcome: "revert_to_followup", runId: record.runId };
    }
    if (record?.status === "sent" || record?.status === "delivered") {
      const position = await findPersistentPosition(
        session,
        record.runId,
        record.text,
        record.afterSeq,
      );
      if (position !== undefined) {
        records[claimId] = {
          ...record,
          status: "delivered",
          seq: position.seq,
          offset: position.offset,
        };
        await persistClaims();
        return {
          outcome: "complete_delivered",
          runId: record.runId,
          seq: position.seq,
          offset: position.offset,
        };
      }
      if (record.status === "delivered") return { outcome: "delivered_position_unknown", runId: record.runId };
      return { outcome: "unknown", runId: record.runId };
    }
  }
  if (params.lookupOnly === true) return { outcome: "unknown", runId: params.runId };
  const run = session.run;
  if (!run || (params.runId !== undefined && params.runId !== run.id)) return { outcome: "revert_to_followup" };
  if (run.steer === undefined) return { outcome: "revert_to_followup" };
  await correlate(session, run.id);
  const afterSeq = await latestSeq(session, run.id);
  if (claimId.length > 0) {
    records[claimId] = {
      text,
      runId: run.id,
      afterSeq,
      status: "sent",
    };
    await persistClaims();
  }
  let settledPosition: Json | undefined;
  session.steerClaims.push({
    runId: run.id,
    text,
    afterSeq,
    settle: value => {
      settledPosition = value;
    },
    fail: () => {
      settledPosition = { outcome: "unknown" };
    },
  });
  const dropClaim = () => {
    session.steerClaims = session.steerClaims.filter(
      claim => claim.runId !== run.id || claim.text !== text || claim.afterSeq !== afterSeq,
    );
  };
  let outcome: unknown;
  try {
    if (sessions.get(sessionId) === session && session.run === run) {
      emit("steering-cut", { sessionId, runId: run.id, claimId });
      outcome = await run.steer(text);
    } else {
      outcome = "revert_to_followup";
    }
  } catch (error) {
    dropClaim();
    throw error;
  }
  if (outcome === "revert_to_followup") {
    dropClaim();
    if (claimId.length > 0) {
      records[claimId] = { ...records[claimId]!, status: "reverted" };
      await persistClaims();
    }
    return { outcome: "revert_to_followup", runId: run.id };
  }
  if (outcome !== "complete_delivered") {
    // Any other outcome is already queued by the SDK; the input must not be sent again.
    dropClaim();
    const queuedRun =
      typeof outcome === "object" && outcome !== null
        ? ((outcome as Json).run as { id?: unknown } | undefined)
        : undefined;
    const queuedRunId = typeof queuedRun?.id === "string" ? queuedRun.id : null;
    if (claimId.length > 0) {
      records[claimId] = {
        ...records[claimId]!,
        status: "queued",
        queuedRunId,
      };
      await persistClaims();
    }
    return { outcome: "queued", runId: queuedRunId };
  }
  await correlate(session, run.id);
  const timeoutSetting = process.env.STEER_POSITION_TIMEOUT_MS;
  const configuredTimeout = timeoutSetting === undefined ? Number.NaN : Number(timeoutSetting);
  const positionTimeoutMs =
    Number.isFinite(configuredTimeout) && configuredTimeout >= 0 ? configuredTimeout : 5000;
  const deadline = Date.now() + positionTimeoutMs;
  while (settledPosition === undefined && Date.now() < deadline) {
    await new Promise(resolve => setTimeout(resolve, 25));
    await correlate(session, run.id);
  }
  if (settledPosition !== undefined) {
    if (claimId.length > 0 && records[claimId]) {
      const position = settledPosition as { seq?: number; offset?: string };
      records[claimId] = {
        ...records[claimId]!,
        status: "delivered",
        ...(typeof position.seq === "number" ? { seq: position.seq } : {}),
        ...(typeof position.offset === "string" ? { offset: position.offset } : {}),
      };
      await persistClaims();
    }
    return settledPosition;
  }
  // Delivery is confirmed; the persistent position was not observable yet.
  dropClaim();
  if (claimId.length > 0 && records[claimId]) {
    records[claimId] = { ...records[claimId]!, status: "delivered" };
    await persistClaims();
  }
  return { outcome: "delivered_position_unknown", runId: run.id };
}

async function cancel(params: Json): Promise<Json> {
  const session = sessions.get(String(params.sessionId ?? ""));
  if (!session?.run) return { acknowledged: true };
  if (params.runId !== undefined && params.runId !== session.run.id) return { acknowledged: false };
  await session.run.cancel();
  return { acknowledged: true };
}

async function history(params: Json): Promise<Json> {
  const session = sessions.get(String(params.sessionId ?? ""));
  if (!session) throw new Error("Cursor SDK Session is not prepared");
  const runId = typeof params.runId === "string" ? params.runId : session.runId;
  if (!runId) return { messages: [] };
  const events = await allRunEvents(session, runId);
  return { messages: userEvents(events).map(event => ({ seq: event.seq, text: eventText(event) })) };
}

async function release(params: Json): Promise<Json> {
  const sessionId = String(params.sessionId ?? "");
  const session = sessions.get(sessionId);
  if (session) {
    session.agent.close();
    sessions.delete(sessionId);
  }
  return {};
}

const sessionOperations = new Map<string, Promise<Json>>();

async function changeSession(method: string, params: Json): Promise<Json> {
  const id = String(params.sessionId ?? "");
  const previous = sessionOperations.get(id);
  if (previous && method !== "release") throw new BeforeSend("Cursor SDK Session is busy");
  const operation = (async () => {
    if (previous) await previous.catch(() => undefined);
    if (method === "release") return release(params);
    if (method === "send") return sendTurn(params);
    return createOrResumeAgent(params);
  })();
  sessionOperations.set(id, operation);
  try {
    return await operation;
  } finally {
    if (sessionOperations.get(id) === operation) sessionOperations.delete(id);
  }
}

async function dispatch(request: Json): Promise<Json> {
  const method = String(request.method ?? "");
  const params = (request.params ?? {}) as Json;
  switch (method) {
    case "initialize":
      await loadSdk();
      return { available: true, version: await sdkVersion() };
    case "auth":
      return authStatus();
    case "models":
      return { models: await listSdkModels() };
    case "agent":
    case "send":
    case "release":
      return changeSession(method, params);
    case "steer":
      return steer(params);
    case "cancel":
      return cancel(params);
    case "history":
      return history(params);
    default:
      throw new Error(`Unsupported Cursor SDK bridge method: ${method}`);
  }
}

async function serve(): Promise<void> {
  await mkdir(stateRoot, { recursive: true });
  const pending = new Map<number, PendingRequest>();
  const reader = createInterface({ input: process.stdin, crlfDelay: Infinity });
  const close = (error: Error) => {
    for (const request of pending.values()) request.reject(error);
    pending.clear();
    for (const session of sessions.values()) {
      for (const claim of session.steerClaims) claim.fail(error);
      session.steerClaims = [];
      session.agent.close();
    }
    sessions.clear();
  };
  reader.on("line", line => {
    if (line.trim().length === 0) return;
    let request: Json;
    try {
      request = JSON.parse(line) as Json;
    } catch {
      return;
    }
    const id = typeof request.id === "number" ? request.id : null;
    if (id === null) return;
    const settle = (result: Json) => {
      pending.delete(id);
      writeJson({ id, result });
    };
    const fail = (error: unknown) => {
      pending.delete(id);
      writeJson({ id, error: { message: failure(error), ...(error instanceof BeforeSend ? { notSent: true } : {}) } });
    };
    pending.set(id, { resolve: settle, reject: error => fail(error) });
    // Slow operations (send, steer, wait) must not block later requests.
    void dispatch(request).then(settle, fail);
  });
  reader.on("close", () => close(new Error("Cursor SDK bridge input closed")));
  process.on("SIGTERM", () => process.exit(0));
  process.on("SIGINT", () => process.exit(0));
}

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  if (args.includes("--version")) {
    await loadSdk();
    process.stdout.write(`${await sdkVersion()}\n`);
    return;
  }
  if (args[0] === "status") {
    try {
      writeJson(await authStatus());
    } catch (error) {
      writeJson({ isAuthenticated: false, detail: failure(error), checked: false });
      process.exitCode = 1;
    }
    return;
  }
  if (args[0] === "login") {
    const { Cursor } = await loadSdk();
    const result = await Cursor.auth.login({ openBrowser: true, apiKeyName: "Sdable Desktop" });
    writeJson({ email: result.email ?? null });
    return;
  }
  if (args[0] === "models") {
    try {
      writeJson({ models: await listSdkModels(true) });
    } catch (error) {
      const message = failure(error);
      const code =
        (error instanceof Error && error.constructor.name === "AuthenticationError") ||
        /authenticat|api key|logged|log in|unauthor/i.test(message)
          ? "authentication_required"
          : "models_unavailable";
      writeJson({ error: { code, message } });
      process.exitCode = 2;
    }
    return;
  }
  if (args[0] === "serve") {
    await serve();
    return;
  }
  throw new Error(`Unsupported Cursor SDK bridge command: ${args.join(" ")}`);
}

const invokedDirectly =
  process.argv[1] !== undefined &&
  pathToFileURL(process.argv[1]).href === import.meta.url;
if (invokedDirectly) {
  void main().catch(error => {
    process.stderr.write(`${failure(error)}\n`);
    process.exitCode = 1;
  });
}
