import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { OpenSpecRuntimeStatus } from "../../apps/desktop/src/types/semantics.ts";
import type { AgentAuthenticationOptionStatus, AgentConnectorStatus, AgentConnectorUpdateState, AgentMetadataCache, AgentTurn } from "../../apps/desktop/src/types/session.ts";
import { invoke, safeText } from "./native-webdriver.ts";
import { installVerifiedAgentConnector } from "./agentConnectorInstall.ts";

interface Context {
  native: { endpoint: string; id: string };
  identifier: string;
  phase: (phase: string) => void;
  save: (name: string, value: unknown) => void;
}

export async function prepareDefinitionCodex(ctx: Context) {
  ctx.phase("real-codex-prepare");
  const catalog = await prepareDefinitionAgent(ctx, "codex");
  const models = catalog.entries.codex?.models ?? [];
  const model = models.find(item => item.isDefault) ?? models[0];
  assert.ok(model, "The settled Codex Provider catalog has no model");
  const selection = await setDefinitionAgentDefault(ctx, "codex", model);
  return { model, selection };
}

async function settled<T>(label: string, read: () => Promise<T | undefined>, timeout = 120_000): Promise<T> {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await read();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: timeout, intervals: [250], message: label }).toBe(true);
  return result;
}

export async function prepareDefinitionAgent(ctx: Context, adapter: string): Promise<AgentMetadataCache> {
  assert.match(ctx.identifier, /^com\.sdable\.desktop\.definitionconfirmationtest\.[a-f0-9]{32}$/);
  const call = <T>(command: string, args: Record<string, unknown> = {}, timeout = 120_000) =>
    invoke<T>(ctx.native.endpoint, ctx.native.id, command, args, timeout);
  const observation: Record<string, unknown> = { adapter, classification: "incomplete", phase: "node" };
  const log = `definition-${adapter}-preparation-${randomUUID()}.json`;
  const record = (key: string, value: unknown) => { observation[key] = value; ctx.save(log, observation); };
  try {
    ctx.phase(`definition-${adapter}-discover-node`);
    const discovered = await call<OpenSpecRuntimeStatus>("probe_openspec_runtime");
    record("nodeDiscovery", discovered);
    const node = [discovered.node, ...discovered.nodeCandidates].find(item => item.available && item.supported && item.command);
    assert.ok(node?.command, "Settings Node discovery found no supported executable");
    const selected = await call<OpenSpecRuntimeStatus>("select_node_runtime", { command: node.command });
    record("nodeSelection", selected);
    assert.ok(selected.node.available && selected.node.supported && selected.node.command);

    record("phase", "runtime");
    const catalog = await call<AgentMetadataCache>("get_agent_catalog");
    const definition = catalog.definitions.find(item => item.adapter === adapter);
    assert.ok(definition?.runtimeOptions.length, `No declared runtime options for ${adapter}`);
    record("declaredOptions", definition.runtimeOptions);
    const current = catalog.connectionLayers?.find(item => item.adapter === adapter)?.runtimeSelection;
    const optionIds = [...new Set([current, ...definition.runtimeOptions.map(item => item.id)])]
      .filter((id): id is string => Boolean(id && definition.runtimeOptions.some(item => item.id === id)));
    const discoveries: unknown[] = [];
    let available = false;
    for (const optionId of optionIds) {
      if (adapter === "codex" && optionId === "codex-app") await call("use_codex_app_executable");
      else {
        assert.equal(optionId, definition.runtimeOptions[0]!.id, "No Settings selector for this runtime option");
        await call("use_system_agent_executable", { adapter });
      }
      await call("check_agent_runtime", { adapter, optionId });
      const layer = await settled(`${adapter}/${optionId} runtime discovery`, async () => {
        const observed = await call<AgentMetadataCache>("get_agent_catalog");
        const value = observed.connectionLayers?.find(item => item.adapter === adapter);
        if (!value || value.nextAction === "checking") return undefined;
        return value.availability.options.some(item => item.id === optionId) ? value : undefined;
      });
      discoveries.push({ optionId, layer }); record("runtimeDiscoveries", discoveries);
      const option = layer.availability.options.find(item => item.id === optionId)!;
      if (option.available) { available = true; record("selectedRuntime", option); break; }
    }
    assert.ok(available, `No declared ${adapter} runtime is available; see the recorded Settings discoveries`);

    record("phase", "connector");
    let connector = await call<AgentConnectorStatus>("get_agent_connector_status", { adapter });
    record("connectorBefore", connector);
    if (connector.state === "missing") connector = await installVerifiedAgentConnector(adapter,
      async () => { const result = await call<AgentConnectorUpdateState[]>("check_agent_connector_updates", {}, 16 * 60_000); record("connectorDiscovery", result); return result; },
      async confirmationToken => { const result = await call<AgentConnectorStatus>("install_agent_connector", { adapter, confirmationToken }, 16 * 60_000); record("connectorInstallation", result); return result; });
    record("connector", connector);
    assert.ok(connector.state === "ready" || connector.state === "notRequired", "Host requires a usable verified connector");

    record("phase", "authentication");
    const auth = definition.authenticationOptions.find(item => item.credentialKind === "account")
      ?? definition.authenticationOptions[0];
    assert.ok(auth, `No declared authentication option for ${adapter}`);
    await call("set_agent_authentication_selection", { adapter, authenticationId: auth.id });
    record("authenticationSelection", { id: auth.id, credentialKind: auth.credentialKind });
    if (auth.credentialKind === "account") {
      const status = await call<AgentAuthenticationOptionStatus>("refresh_agent_account_authentication", { adapter });
      record("accountAuthentication", status);
      assert.equal(status.authenticationId, auth.id); assert.equal(status.state, "ready");
    }
    record("phase", "connection");
    const connected = await call("prepare_agent_target", { adapter }); record("connection", connected);
    assert.equal(connected, "connected");
    await call("refresh_agent_models", { adapter });
    const ready = await settled(`${adapter} model catalog`, async () => {
      const value = await call<AgentMetadataCache>("get_agent_catalog");
      const discovery = value.modelDiscovery?.[adapter];
      if (discovery?.state === "failed" || discovery?.state === "authenticationRequired") {
        record("modelDiscovery", discovery); throw new Error(`${adapter} model discovery: ${discovery.state}: ${discovery.detail}`);
      }
      return discovery?.state === "ready" && value.entries[adapter]?.models.length ? value : undefined;
    });
    record("readyCatalogEntry", ready.entries[adapter]);
    record("classification", "prepared");
    return ready;
  } catch (error) {
    record("classification", "unavailable"); record("failure", safeText(error)); throw error;
  }
}

export async function setDefinitionAgentDefault(ctx: Context, adapter: string, model: {
  id: string; defaultReasoningEffort?: string | null; defaultServiceTier?: string | null;
}) {
  const selection = { agent: adapter, model: model.id, reasoningEffort: model.defaultReasoningEffort ?? null,
    serviceTier: model.defaultServiceTier ?? null, managedExecutionPermission: "requestApproval" as const };
  const current = await invoke<IntentProjection>(ctx.native.endpoint, ctx.native.id, "get_agent_intents");
  await invoke(ctx.native.endpoint, ctx.native.id, "save_agent_intents", { expectedRevision: current.configuration.revision,
    configuration: { defaultSelections: [selection], intents: {} } });
  return selection;
}

export async function waitDefinitionTurn(ctx: Context, sessionId: string, turnId: string, label: string): Promise<AgentTurn> {
  const observations: unknown[] = [];
  let last = "";
  return settled(`${label} exact queued Turn`, async () => {
    const turns = await invoke<AgentTurn[]>(ctx.native.endpoint, ctx.native.id, "list_agent_turns", { sessionId });
    const turn = turns.find(item => item.id === turnId);
    const snapshot = JSON.stringify(turn ?? null);
    if (snapshot !== last) {
      last = snapshot; observations.push({ observedAt: new Date().toISOString(), turns });
      ctx.save(`${label}-turn-observations.json`, observations);
    }
    return turn && ["completed", "failed", "interrupted"].includes(turn.status) ? turn : undefined;
  }, 10 * 60_000);
}
