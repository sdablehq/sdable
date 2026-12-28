import { existsSync, readFileSync, readdirSync } from "node:fs";
import { dirname, join } from "node:path";
import { verifyPreparation } from "./native-history-continuation.ts";
import { randomUUID } from "node:crypto";
import assert from "node:assert/strict";
import type { AgentEventPage, AgentMetadataCache } from "../../apps/desktop/src/types/session.ts";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import { seedNativeCodexConnector } from "./agentConnectorInstall.ts";
import { invoke, selectNativeCodexAccount, startNativeTurn } from "./native-webdriver.ts";

import { crc32, deflateSync } from "node:zlib";

// Synthetic test fixture only. The prompt does not reveal the colours.
function quadrants() {
  const word = (n: number) => {
    const b = Buffer.alloc(4);
    b.writeUInt32BE(n);
    return b;
  };
  const chunk = (name: string, data: Buffer) => {
    const bytes = Buffer.concat([Buffer.from(name), data]);
    return Buffer.concat([word(data.length), bytes, word(crc32(bytes))]);
  };
  const side = 512;
  const rows = Buffer.alloc(side * (side * 3 + 1));
  const palette = [
    [255, 0, 0],
    [0, 255, 0],
    [0, 0, 255],
    [255, 255, 0],
  ];
  for (let y = 0; y < side; y++)
    for (let x = 0; x < side; x++) {
      rows.set(palette[(y >= side / 2 ? 2 : 0) + (x >= side / 2 ? 1 : 0)]!, y * (side * 3 + 1) + 1 + 3 * x);
    }
  return Buffer.concat([
    Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", Buffer.concat([word(side), word(side), Buffer.from([8, 2, 0, 0, 0])])),
    chunk("IDAT", deflateSync(rows)),
    chunk("IEND", Buffer.alloc(0)),
  ]);
}
export const syntheticImage = quadrants();
export async function verifyAttachment(
  endpoint: string,
  id: string,
  appData: string,
  projectId: string,
  bytes: Buffer,
  source: string,
) {
  assert.ok(bytes.equals(syntheticImage));
  seedNativeCodexConnector(appData);
  const call = <T>(command: string, args: Record<string, unknown> = {}) =>
    invoke<T>(endpoint, id, command, args, 120000);
  const adapter = "codex";
  const status = await call<{ state: string }>("get_agent_connector_status", { adapter });
  assert.equal(status.state, "ready");
  console.log("Verified Codex connector");
  await selectNativeCodexAccount(endpoint, id);
  await call("prepare_agent_target", { adapter });
  await call("refresh_agent_models", { adapter });
  const catalog = await call<AgentMetadataCache>("get_agent_catalog");
  const models = catalog.entries?.codex?.models;
  const model = models?.find((m) => m.isDefault) ?? models?.[0];
  assert.ok(model, "Missing Codex model");
  const intents = await call<IntentProjection>("get_agent_intents");
  const selection = { model: model.id, reasoningEffort: model.defaultReasoningEffort ?? null, serviceTier: null };
  await call("save_agent_intents", {
    expectedRevision: intents.configuration.revision,
    configuration: {
      defaultSelections: [{ agent: adapter, ...selection, managedExecutionPermission: "requestApproval" }],
      intents: {},
      subagentModelPreference: "balanced",
    },
  });
  const definition = process.env.SDABLE_LFS_LIVE_DEFINITION;
  if (definition !== "only") {
    console.log("Starting isolated image check", model.id);
    const { session, turn } = await startNativeTurn(endpoint, id, {
      projectId,
      sessionSpace: "changes",
      subject: null,
      contextChangeIds: [],
      trigger: "projectAssistant",
      adapter,
      ...selection,
      content:
        "Use only the attached image. Do not use tools or read or modify any files. List the four quadrant colours in reading order (top left, top right, bottom left, bottom right). Reply with just four English colour names separated by spaces.",
      images: ["data:image/png;base64," + bytes.toString("base64")],
      imageOffsets: [0],
      outputLocale: "en-US",
      permissionMode: "requestApproval",
      turnId: randomUUID(),
      messageSource: "composer",
      messageTitle: null,
    });
    assert.equal(turn.status, "completed");
    assert.ok(turn.providerTurnId);
    const history = await call<AgentEventPage>("list_agent_events", {
      sessionId: session.id,
      limit: 100,
      restoreAgentHistory: false,
    });
    assert.equal(history.hasMore, false);
    assert.ok(history.messages.every((m) => m.kind !== "toolCall" && m.parts.every((p) => p.kind !== "toolCall")));
    const message = history.messages.find((m) => m.kind === "userMessage");
    assert.equal(message?.images?.length, 1);
    assert.ok(message?.images?.[0] === "data:image/png;base64," + bytes.toString("base64"), "Saved attachment changed");
    console.log("Verified the persisted message image against the LFS payload");
    const answer = history.messages
      .filter((m) => m.kind === "assistantMessage")
      .flatMap((m) => m.parts)
      .filter((p) => p.kind === "text" && p.messagePhase !== "commentary")
      .map((p) => (p.kind === "text" ? p.text : ""))
      .join("")
      .trim()
      .toLowerCase();
    assert.match(answer, /^red\W+green\W+blue\W+yellow\W*$/);
    console.log("Codex recognized the four quadrants in order, with no tool calls");
  }
  if (definition !== "1" && definition !== "only") return;
  const draft = await call<{id: string; stage: string}>("create_change", {
    projectId, title: "Verify fixture preparation", commandId: randomUUID(), outputLocale: "en-US",
    description: "Only prepare the Draft instructions in this synthetic project.",
  });
  assert.equal(draft.stage, "Draft");
  // Definition material is temporary. Inspect only this fixture's newly created worktrees.
  const registrations = join(source, ".git/worktrees");
  let matched = false;
  const observer = setInterval(() => {
    if (matched || !existsSync(registrations)) return;
    try {
      for (const entry of readdirSync(registrations)) {
        const checkout = dirname(readFileSync(join(registrations, entry, "gitdir"), "utf8").trim());
        if (checkout !== source && readFileSync(join(checkout, "example.bin")).equals(bytes)) matched = true;
      }
    } catch {
      // Worktree creation and cleanup can race this sample.
    }
  }, 50);
  try {
    const result = await startNativeTurn(endpoint, id, {
      projectId, sessionSpace: "changes", subject: { kind: "change", changeId: draft.id },
      trigger: "changeNewSession", adapter, ...selection,
      content: "Call sdable_get_openspec_definition_instructions exactly once for this synthetic Draft and report success. Only use this tool. Do not edit files, submit or approve a Definition, execute a Change, or use shell tools.",
      images: [], outputLocale: "en-US", permissionMode: "requestApproval", turnId: randomUUID(),
      messageSource: "composer", messageTitle: null,
    });
    assert.equal(result.turn.status, "completed");
    await verifyPreparation(endpoint, id, result.turn);
    assert.ok(matched, "Did not observe the verified bytes in the temporary Definition worktree");
    console.log("Verified Codex Definition preparation receipt and temporary worktree bytes");
  } finally {
    clearInterval(observer);
  }
}
