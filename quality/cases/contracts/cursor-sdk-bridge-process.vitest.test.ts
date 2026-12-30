import { spawn, spawnSync } from "node:child_process";
import { mkdtemp, mkdir, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createInterface } from "node:readline";
import { expect, test } from "vitest";

const sidecar = fileURLToPath(
  new URL("../../../apps/desktop/sidecars/cursor-sdk/sdable-cursor-sdk.ts", import.meta.url),
);

const fakeSdkSource = `
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const delay = ms => new Promise(resolve => setTimeout(resolve, ms));
const authMarker = process.env.FAKE_CURSOR_AUTH_MARKER;
export class JsonlLocalAgentStore {
  constructor(root) {
    this.root = root;
    this.file = join(root, "run-events.json");
    try {
      this.events = JSON.parse(readFileSync(this.file, "utf8"));
    } catch {
      this.events = [];
    }
    this.runEvents = {
      list: async ({ runId, afterOffset, limit }) => {
        let items = this.events.filter(event => event.runId === runId);
        if (afterOffset) {
          const index = items.findIndex(event => event.offset === afterOffset);
          items = index >= 0 ? items.slice(index + 1) : items;
        }
        return { items: items.slice(0, limit ?? 1000) };
      },
      append: async ({ runId, eventType, payload }) => {
        const event = { runId, seq: this.events.length + 1, offset: "offset-" + (this.events.length + 1), eventType, payload };
        this.events.push(event);
        writeFileSync(this.file, JSON.stringify(this.events));
        return event;
      },
    };
  }
}
let nextAgent = 0;
const agents = new Map();
export const Cursor = {
  auth: {
    status: async () =>
      authMarker === undefined || existsSync(authMarker)
        ? { status: "logged-in", email: "fixture@example.com", backendUrl: "https://fixture" }
        : { status: "logged-out" },
    login: async () => {
      if (authMarker !== undefined) writeFileSync(authMarker, "1");
      return { email: "fixture@example.com" };
    },
  },
  models: {
    list: async () => [{
      id: "composer-2",
      displayName: "Composer 2",
      parameters: [
        { id: "effort", displayName: "Reasoning", values: [{ value: "low" }, { value: "high" }] },
        { id: "speed", displayName: "Speed", values: [{ value: "standard" }, { value: "fast" }] },
      ],
      variants: [{ params: [{ id: "effort", value: "high" }, { id: "speed", value: "fast" }], displayName: "High fast", isDefault: true }],
    }],
  },
};
function makeAgent(agentId) {
  const runs = [];
  return {
    agentId,
    async send(message, options) {
      if (process.env.DELAY_SEND) await new Promise(resolve => setTimeout(resolve, 60));
      const runId = "run-" + (runs.length + 1);
      const store = storeFor(agentId);
      const run = {
        id: runId,
        agentId,
        status: "running",
        async steer(text) {
          const append = async () => {
            await store.runEvents.append({
              runId,
              eventType: "run_stream_event",
              payload: { type: "sdk_message", message: { type: "user", agent_id: agentId, run_id: runId, message: { role: "user", content: [{ type: "text", text }] } } },
            });
          };
          if (process.env.FAKE_CURSOR_EVENT_OMIT === "1") {
            return "complete_delivered";
          }
          if (process.env.FAKE_CURSOR_EVENT_AFTER_RECEIPT === "1") {
            setTimeout(() => void append(), 50);
            return "complete_delivered";
          }
          await append();
          if (process.env.FAKE_CURSOR_STEER_THROW === "1") {
            throw new Error("fixture steer failed after append");
          }
          return "complete_delivered";
        },
        async cancel() {
          run.status = "cancelled";
        },
        async wait() {
          await delay(30);
          if (run.status === "cancelled") return { id: runId, status: "cancelled", result: "partial" };
          const structuredOutput = options.outputSchema?.properties?.count?.type === "integer" ? { count: 7 } : undefined;
          return { id: runId, status: "finished", result: "reply", durationMs: 5, structuredOutput };
        },
      };
      runs.push(run);
      const text = typeof message === "string" ? message : message.text;
      await store.runEvents.append({
        runId,
        eventType: "run_stream_event",
        payload: { type: "sdk_message", message: { type: "user", agent_id: agentId, run_id: runId, message: { role: "user", content: [{ type: "text", text }] } } },
      });
      options.onDelta?.({ update: { type: "text-delta", text: "early" } });
      setTimeout(() => {
        options.onDelta?.({ update: { type: "user-message-appended", userMessage: { text } } });
        options.onDelta?.({ update: { type: "text-delta", text: "reply" } });
      }, 5);
      return run;
    },
    close() {},
  };
}
const stores = new Map();
function storeFor(agentId) {
  if (!stores.has(agentId)) stores.set(agentId, new JsonlLocalAgentStore(agentId));
  return stores.get(agentId);
}
export const Agent = {
  async create(options) {
    if (process.env.DELAY_OPEN) await new Promise(resolve => setTimeout(resolve, 60));
    const agentId = "agent-" + (++nextAgent);
    stores.set(agentId, options.local.store);
    const agent = makeAgent(agentId);
    agents.set(agentId, agent);
    return agent;
  },
  async resume(agentId, options) {
    stores.set(agentId, options.local.store);
    const agent = makeAgent(agentId);
    agents.set(agentId, agent);
    return agent;
  },
};
`;

type Bridge = {
  child: ReturnType<typeof spawn>;
  request(method: string, params?: unknown): Promise<unknown>;
  events: Array<Record<string, unknown>>;
  close(): void;
  root: string;
  sdkRoot: string;
};

async function fakeSdkDirectory(root: string): Promise<string> {
  const sdkRoot = join(root, "fake-sdk");
  await mkdir(join(sdkRoot, "dist", "esm"), { recursive: true });
  await writeFile(join(sdkRoot, "package.json"), JSON.stringify({ name: "@cursor/sdk", version: "1.5.6", type: "module" }));
  await writeFile(join(sdkRoot, "dist", "esm", "index.js"), fakeSdkSource);
  return sdkRoot;
}

async function startBridge(
  existingRoot?: string,
  extraEnv: Record<string, string> = {},
): Promise<Bridge> {
  const root = existingRoot ?? (await mkdtemp(join(tmpdir(), "sdable-cursor-sdk-bridge-")));
  const sdkRoot = await fakeSdkDirectory(root);
  const child = spawn(process.execPath, [sidecar, "serve"], {
    env: {
      ...process.env,
      ...extraEnv,
      SDABLE_CURSOR_SDK_ROOT: sdkRoot,
      SDABLE_CURSOR_SDK_STATE_ROOT: join(root, "state"),
    },
    stdio: ["pipe", "pipe", "inherit"],
  });
  const events: Array<Record<string, unknown>> = [];
  const pending = new Map<number, (value: { result?: unknown; error?: unknown }) => void>();
  let nextId = 0;
  const reader = createInterface({ input: child.stdout! });
  reader.on("line", line => {
    const value = JSON.parse(line) as Record<string, unknown>;
    if (typeof value.id === "number") {
      pending.get(value.id)?.({ result: value.result, error: value.error });
      pending.delete(value.id);
      return;
    }
    events.push(value);
  });
  return {
    child,
    request: (method, params = {}) =>
      new Promise((resolve, reject) => {
        const id = ++nextId;
        const timer = setTimeout(() => reject(new Error(`bridge did not answer ${method}`)), 10_000);
        pending.set(id, value => {
          clearTimeout(timer);
          if (value.error !== undefined) {
            reject(new Error(JSON.stringify(value.error)));
            return;
          }
          resolve(value.result);
        });
        child.stdin!.write(`${JSON.stringify({ id, method, params })}\n`);
      }),
    events,
    close: () => child.kill(),
    root,
    sdkRoot,
  };
}

function runSidecarCli(
  root: string,
  args: string[],
  extraEnv: Record<string, string> = {},
): { status: number | null; stdout: string; stderr: string } {
  const result = spawnSync(process.execPath, [sidecar, ...args], {
    env: {
      ...process.env,
      ...extraEnv,
      SDABLE_CURSOR_SDK_ROOT: join(root, "fake-sdk"),
      SDABLE_CURSOR_SDK_STATE_ROOT: join(root, "state"),
    },
    encoding: "utf8",
  });
  return { status: result.status, stdout: result.stdout, stderr: result.stderr };
}

async function waitForEvent(
  bridge: Awaited<ReturnType<typeof startBridge>>,
  name: string,
): Promise<Record<string, unknown>> {
  for (let index = 0; index < 200; index += 1) {
    const event = bridge.events.find(value => value.event === name);
    if (event) return event;
    await new Promise(resolve => setTimeout(resolve, 10));
  }
  throw new Error(`bridge did not emit ${name}: ${JSON.stringify(bridge.events)}`);
}

async function openSession(bridge: Bridge, agentId?: string): Promise<void> {
  const initialized = (await bridge.request("initialize")) as Record<string, unknown>;
  expect(initialized.version).toBe("1.5.6");
  const models = (await bridge.request("models")) as { models: Array<Record<string, unknown>> };
  expect(models.models).toHaveLength(1);
  expect(models.models[0]!.displayName).toBe("Composer 2");
  expect(Array.isArray(models.models[0]!.parameters)).toBe(true);
  expect(Array.isArray(models.models[0]!.variants)).toBe(true);
  const agent = (await bridge.request("agent", {
    sessionId: "session",
    cwd: "/workspace",
    model: "composer-2",
    reasoningEffort: "high",
    serviceTier: "fast",
    permissionMode: "fullAccess",
    ...(agentId === undefined ? {} : { agentId }),
  })) as Record<string, unknown>;
  expect(agent.agentId).toBe("agent-1");
}

test("a requested schema is forwarded and SDK data stays separate from the rendered text", async () => {
  const bridge = await startBridge();
  try {
    await openSession(bridge);
    await bridge.request("send", {
      sessionId: "session",
      text: "count apples",
      model: "composer-2",
      outputSchema: { type: "object", properties: { count: { type: "integer" } }, required: ["count"], additionalProperties: false },
    });
    expect(await waitForEvent(bridge, "turn-completed")).toMatchObject({
      structuredOutput: { count: 7 },
      text: "reply",
    });
  } finally {
    bridge.close();
  }
});

test("event and receipt order both settle same-text appends by persistent sequence", async () => {
  const bridge = await startBridge();
  try {
    await openSession(bridge);
    const send = (await bridge.request("send", {
      sessionId: "session",
      text: "first prompt",
      images: [],
      model: "composer-2",
      reasoningEffort: "high",
      serviceTier: "fast",
    })) as Record<string, unknown>;
    expect(send.accepted).toBe(true);
    expect(await waitForEvent(bridge, "delta")).toMatchObject({ runId: send.runId, text: "early" });
    expect(await bridge.request("steer", {
      sessionId: "session", runId: "stale", text: "wrong", claimId: "stale",
    })).toEqual({ outcome: "revert_to_followup" });

    expect(await bridge.request("steer", {
      sessionId: "session", runId: send.runId, text: "wrong", claimId: "missing", lookupOnly: true,
    })).toEqual({ outcome: "unknown", runId: send.runId });
    const first = (await bridge.request("steer", { sessionId: "session", text: "same", claimId: "claim-1" })) as Record<string, unknown>;
    const second = (await bridge.request("steer", { sessionId: "session", text: "same", claimId: "claim-2" })) as Record<string, unknown>;
    expect(first.outcome).toBe("complete_delivered");
    expect(second.outcome).toBe("complete_delivered");
    expect(first.seq).not.toBe(second.seq);

    const duplicate = (await bridge.request("steer", { sessionId: "session", text: "same", claimId: "claim-1" })) as Record<string, unknown>;
    expect(duplicate.outcome).toBe("complete_delivered");
    expect(duplicate.seq).toBe(first.seq);

    expect(await waitForEvent(bridge, "turn-completed")).not.toHaveProperty("structuredOutput");
  } finally {
    bridge.close();
  }
});

test("a persistent event that lands after the receipt is still attributed", async () => {
  process.env.FAKE_CURSOR_EVENT_AFTER_RECEIPT = "1";
  const bridge = await startBridge();
  try {
    await openSession(bridge);
    await bridge.request("send", {
      sessionId: "session",
      text: "first prompt",
      images: [],
      model: "composer-2",
      reasoningEffort: "high",
      serviceTier: "fast",
    });
    const result = (await bridge.request("steer", { sessionId: "session", text: "late", claimId: "claim-late" })) as Record<string, unknown>;
    expect(result.outcome).toBe("complete_delivered");
    expect(typeof result.seq).toBe("number");
  } finally {
    delete process.env.FAKE_CURSOR_EVENT_AFTER_RECEIPT;
    bridge.close();
  }
});

test("a failed steer retry re-reads the same claim after its cursor and skips the initial input", async () => {
  process.env.FAKE_CURSOR_STEER_THROW = "1";
  const bridge = await startBridge();
  try {
    await openSession(bridge);
    await bridge.request("send", {
      sessionId: "session",
      text: "same",
      images: [],
      model: "composer-2",
      reasoningEffort: "high",
      serviceTier: "fast",
    });
    await expect(
      bridge.request("steer", { sessionId: "session", text: "same", claimId: "claim-retry" }),
    ).rejects.toThrow("fixture steer failed after append");

    delete process.env.FAKE_CURSOR_STEER_THROW;
    const retried = (await bridge.request("steer", {
      sessionId: "session",
      text: "same",
      claimId: "claim-retry",
    })) as Record<string, unknown>;
    expect(retried.outcome).toBe("complete_delivered");
    expect(retried.seq).toBe(2);
  } finally {
    delete process.env.FAKE_CURSOR_STEER_THROW;
    bridge.close();
  }
});

test("a restarted bridge cold-reads its persisted claim after the initial input", async () => {
  const root = await mkdtemp(join(tmpdir(), "sdable-cursor-sdk-restart-"));
  const first = await startBridge(root, {
    FAKE_CURSOR_STEER_THROW: "1",
    STEER_POSITION_TIMEOUT_MS: "50",
  });
  try {
    await openSession(first);
    await first.request("send", {
      sessionId: "session",
      text: "same",
      images: [],
      model: "composer-2",
      reasoningEffort: "high",
      serviceTier: "fast",
    });
    await expect(
      first.request("steer", { sessionId: "session", text: "same", claimId: "claim-restart" }),
    ).rejects.toThrow("fixture steer failed after append");
  } finally {
    first.close();
  }

  const second = await startBridge(root);
  try {
    await openSession(second, "agent-1");
    const retried = (await second.request("steer", {
      sessionId: "session",
      text: "same",
      claimId: "claim-restart",
    })) as Record<string, unknown>;
    expect(retried.outcome).toBe("complete_delivered");
    expect(retried.seq).toBe(2);
    const events = JSON.parse(
      await readFile(join(root, "state", "run-events.json"), "utf8"),
    ) as unknown[];
    expect(events).toHaveLength(2);
  } finally {
    second.close();
  }
});

test("delivered without a persistent position keeps the delivery and does not resend", async () => {
  const bridge = await startBridge(undefined, {
    FAKE_CURSOR_EVENT_OMIT: "1",
    STEER_POSITION_TIMEOUT_MS: "50",
  });
  try {
    await openSession(bridge);
    await bridge.request("send", {
      sessionId: "session",
      text: "same",
      images: [],
      model: "composer-2",
      reasoningEffort: "high",
      serviceTier: "fast",
    });
    const first = (await bridge.request("steer", {
      sessionId: "session",
      text: "same",
      claimId: "claim-missing",
    })) as Record<string, unknown>;
    expect(first.outcome).toBe("delivered_position_unknown");
    expect(first.seq).toBeUndefined();

    const retried = (await bridge.request("steer", {
      sessionId: "session",
      text: "same",
      claimId: "claim-missing",
    })) as Record<string, unknown>;
    expect(retried.outcome).toBe("delivered_position_unknown");
    expect(retried.seq).toBeUndefined();
    const events = JSON.parse(
      await readFile(join(bridge.root, "state", "run-events.json"), "utf8"),
    ) as unknown[];
    expect(events).toHaveLength(1);
  } finally {
    bridge.close();
  }
});

test("a stopped run reports the steer as not delivered", async () => {
  const bridge = await startBridge();
  try {
    await openSession(bridge);
    await bridge.request("send", {
      sessionId: "session",
      text: "same",
      images: [],
      model: "composer-2",
      reasoningEffort: "high",
      serviceTier: "fast",
    });
    expect(await bridge.request("cancel", { sessionId: "session", runId: "old" })).toEqual({ acknowledged: false });
    await bridge.request("cancel", { sessionId: "session", runId: "run-1" });
    await waitForEvent(bridge, "turn-cancelled");
    const result = (await bridge.request("steer", {
      sessionId: "session",
      text: "same",
      claimId: "claim-stopped",
    })) as Record<string, unknown>;
    expect(result.outcome).toBe("revert_to_followup");
  } finally {
    bridge.close();
  }
});

test("the bridge login action changes the SDK-reported authentication state", async () => {
  const root = await mkdtemp(join(tmpdir(), "sdable-cursor-sdk-auth-"));
  await fakeSdkDirectory(root);
  const marker = join(root, "auth-marker");
  const before = runSidecarCli(root, ["status", "--format", "json"], {
    FAKE_CURSOR_AUTH_MARKER: marker,
  });
  expect(JSON.parse(before.stdout).isAuthenticated).toBe(false);
  const login = runSidecarCli(root, ["login"], { FAKE_CURSOR_AUTH_MARKER: marker });
  expect(login.status).toBe(0);
  const after = runSidecarCli(root, ["status", "--format", "json"], {
    FAKE_CURSOR_AUTH_MARKER: marker,
  });
  expect(JSON.parse(after.stdout).isAuthenticated).toBe(true);
});

test("release drains opening and sending without letting a second send replace the active run", async () => {
  const bridge = await startBridge(undefined, { DELAY_OPEN: "1", DELAY_SEND: "1" });
  try {
    const params = { sessionId: "session", model: "composer-2", permissionMode: "fullAccess" };
    const opening = bridge.request("agent", params);
    await bridge.request("release", params);
    await opening;
    await expect(bridge.request("send", params)).rejects.toThrow("not prepared");
    await bridge.request("agent", params);
    const sending = bridge.request("send", { ...params, text: "original" });
    await expect(bridge.request("send", { ...params, text: "second" })).rejects.toThrow("busy");
    await bridge.request("release", params);
    await sending;
    await expect(bridge.request("send", params)).rejects.toThrow("not prepared");
  } finally {
    bridge.close();
  }
});
