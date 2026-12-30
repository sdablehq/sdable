import { beforeEach, afterEach, assert, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AgentSettingsContent } from "./AgentSettingsContent";
import { useProjectEntryAgentActions } from "../projects/useProjectEntryAgentActions";
import { locales } from "../../i18n/locales";
import { warmAgentSession } from "../../lib/desktop";
import { sourceErrorId } from "../../lib/errors";
import { applicationStore } from "../../state/application/applicationStore";
import type { AgentMetadataCache } from "../../types/session";
import { agentConfigurationFixture, agentConnectionLayersFixture, agentConnectorUpdateFixture, agentDefinitionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { intentFixture } from "../../../../../quality/fixtures/data/intent";
import "../../styles/app.scss";

const t = locales["zh-CN"];
beforeEach(() => {
  const copy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  return () => { copy.mockRestore(); };
});

afterEach(async () => {
  await cleanup();
  clearMocks();
  applicationStore.setState(applicationStore.getInitialState(), true);
});

function Settings({ catalog, adapter }: { catalog: AgentMetadataCache; adapter: string }) {
  const actions = useProjectEntryAgentActions({ desktop: false, settingsOpen: true, t, setChatSurface: () => {} });
  const projection = intentFixture({ agent: adapter, model: "saved-default", reasoningEffort: null, serviceTier: null, managedExecutionPermission: "requestApproval" });
  projection.configuration.intents.discuss = { selection: { ...projection.configuration.defaultSelections[0]!, model: "saved-intent" }, prompt: "", preferSubagents: false };
  const layers = catalog.connectionLayers?.find(layer => layer.adapter === adapter)!;
  const agentConfiguration = agentConfigurationFixture({ revision: catalog.configurationRevision, runtimeSelections: { [adapter]: layers.runtimeSelection },
    authenticationSelections: { [adapter]: layers.authenticationSelection } });
  const model: Parameters<typeof AgentSettingsContent>[0]["model"] = { application: { t, locale: "zh-CN", agentConfiguration, agentMetadata: catalog, agentSettingsError: null,
    agentCatalogHistorical: false, agentCatalogReadError: null, intentState: { projection, saving: false, error: null, readError: null, saveError: null, save: vi.fn(), refresh: vi.fn() } } };
  return <AgentSettingsContent model={model} initialAdapter={adapter} agentActions={actions} onOpenRuntimeSettings={vi.fn()} />;
}

function host(catalog: AgentMetadataCache) {
  const calls: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "warm_agent_session") throw { code: 40501, message: "controlled warmup refusal",
      data: { errorId: "warm-only", context: { agent: "claude", agentConnectionStage: "protocol" } } };
    if (command === "get_agent_catalog") return catalog;
    if (command === "refresh_agent_models" || command === "prepare_agent_target") calls.push([command, args]);
    return null;
  });
  return calls;
}

async function verifyCatalog(catalog: AgentMetadataCache, adapter: string, expectedDetail: string, method?: "session/new" | "session/set_config_option" | "standalone") {
  const calls = host(catalog);
  const diagnostic = catalog.modelDiscoveryDiagnostics?.[adapter];
  const id = sourceErrorId(diagnostic?.data);
  assert.ok(id);
  assert.equal(catalog.modelDiscovery?.[adapter]?.state, "failed");
  const layer = catalog.connectionLayers?.find(layer => layer.adapter === adapter);
  const warning = layer?.connectionWarning;
  const shared = sourceErrorId(warning?.diagnostic.data) === id;
  const builtin = method === "standalone";
  const healthy = builtin ? "healthy" : "opencode";
  if (method) {
    assert.equal(layer?.runtimeSelection, builtin ? adapter + "-cli" : "custom-acp");
    assert.equal(warning?.stage, "protocol");
    assert.isTrue(shared);
    assert.equal(catalog.modelDiscovery?.[healthy]?.state, "ready");
  }
  const view = await render(<Settings catalog={catalog} adapter={adapter} />);
  const root = view.container;
  await vi.waitFor(() => assert.ok(root.querySelector("#intent-editor-discuss .intent-selection")));
  if (shared) {
    const tab = root.querySelector(".agent-brand-icon--" + adapter)!.closest("button")!;
    if (!builtin) assert.include(tab.textContent ?? "", "Catalog Local");
    assert.ok(tab.querySelector(".agent-tab-warning[role=img]"));
    if (adapter === "opencode") checkOpenCodeWarning(root);
    assert.isNull(root.querySelector(".agent-brand-icon--" + healthy)!.closest("button")!.querySelector(".agent-tab-warning"));
  }
  const owner = root.querySelector(shared ? ".agent-connection-table__row--connection" : ".agent-connections .agent-model-selection__status")!;
  assert.equal(root.querySelectorAll(".error-projection").length, warning && !shared ? 2 : 1);
  assert.include(root.querySelector(".agent-intents__default-row")?.textContent ?? "", "saved-default");
  assert.include(root.querySelector("#intent-editor-discuss")?.textContent ?? "", "saved-intent");
  assert.isNull(root.querySelector(".agent-intents .agent-model-selection__status"));
  assert.include(owner.textContent ?? "", id);
  await userEvent.click(owner.querySelector<HTMLButtonElement>(".error-copy button")!);
  await vi.waitFor(async () => {
    const clipboard = vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "";
    assert.equal(JSON.parse(clipboard).errorId, id);
    assert.include(clipboard, expectedDetail);
    if (shared) {
      const { context } = JSON.parse(JSON.parse(clipboard).diagnosticData);
      assert.equal(context.agent, adapter);
      assert.equal(context.agentConnectionStage, "protocol");
      assert.equal(context.runtime, layer?.runtimeSelection);
      if (builtin) {
        assert.equal(context.discoveryPhase, "modelCatalog");
        assert.isUndefined(context.acp);
        return;
      }
      assert.equal(context.acp.method, method);
      assert.equal(context.acp.phase, "response");
      assert.equal(context.acp.provider, "Custom");
      assert.equal(context.acp.providerSessionId, "catalog");
      assert.isNumber(context.acp.requestId);
      if (method === "session/set_config_option") assert.equal(context.acp.rpcError.code, -32042);
    }
  });
  const retry = [...owner.querySelectorAll("button")].filter(button => button.textContent === (shared ? t.retry : t.agentReinitialize));
  assert.lengthOf(retry, 1);
  assert.isEmpty(calls);
  await userEvent.click(retry[0]!);
  await vi.waitFor(() => assert.deepEqual(calls, [["refresh_agent_models", { adapter }]]));
  return { view, calls, id };
}

for (const kind of ["non-handshake", "independent"]) {
  test("完整设置页目录错误唯一且选择可读 " + kind, async () => {
    const adapter = "opencode";
    const detail = "model catalog read failed";
    const diagnostic = { code: 40501, message: detail, data: { errorId: kind + "-id", technicalDetail: detail } };
    const definition = agentDefinitionFixture({ adapter, name: "OpenCode", mode: "conversational",
      runtimeOptions: [{ id: "opencode-cli", label: "CLI", runtimeContract: "opencode-acp" }] });
    const layers = agentConnectionLayersFixture({ adapter, runtimeSelection: "opencode-cli", nextAction: "none" });
    if (kind === "independent") layers.connectionWarning = { stage: "protocol", detail: "connection refused",
      diagnostic: { code: 40501, message: "other", data: { errorId: "other-id" } } };
    await verifyCatalog({ configurationRevision: "1", definitions: [definition], entries: {}, connectionLayers: [layers],
      modelDiscovery: { [adapter]: { state: "failed", detail } }, modelDiscoveryDiagnostics: { [adapter]: diagnostic } }, adapter, detail);
  });
}

for (const [kind, snapshot, method, detail] of [
  ["EMPTY", import.meta.env.VITE_SDABLE_REVIEW_EMPTY, "session/new", "catalog returned no models"],
  ["SWITCH", import.meta.env.VITE_SDABLE_REVIEW_SWITCH, "session/set_config_option", "catalog model switch refused"],
] as const) {
  test("完整设置页目录错误唯一且选择可读 " + kind, async () => {
    const adapter = "catalog-local";
    const diagnostic = { code: 40501, message: detail, data: { errorId: kind + "-id", technicalDetail: detail,
      context: { agent: adapter, runtime: "custom-acp", agentConnectionStage: "protocol", acp: { method, provider: "Custom", phase: "response",
        providerSessionId: "catalog", requestId: 17, ...(kind === "SWITCH" ? { rpcError: { code: -32042, message: detail } } : {}) } } } };
    const definitions = [agentDefinitionFixture({ adapter: "opencode", name: "OpenCode", mode: "conversational" }),
      agentDefinitionFixture({ adapter, name: "Catalog Local", mode: "conversational",
        runtimeOptions: [{ id: "custom-acp", label: "ACP", runtimeContract: "custom-acp" }] })];
    const layers = agentConnectionLayersFixture({ adapter, runtimeSelection: "custom-acp", nextAction: "none",
      connectionWarning: { stage: "protocol", detail, diagnostic } });
    await verifyCatalog({ configurationRevision: "1", definitions, entries: {}, connectionLayers: [layers],
      modelDiscovery: { [adapter]: { state: "failed", detail }, opencode: { state: "ready", detail: null } },
      modelDiscoveryDiagnostics: { [adapter]: diagnostic } }, adapter, detail, method);
  });
  if (snapshot !== undefined) test("Host " + kind + " 完整设置页唯一目录诊断与重试", () =>
    verifyCatalog(JSON.parse(snapshot), "catalog-local", detail, method));
}

const codex = import.meta.env.VITE_SDABLE_REVIEW_CODEX;
if (codex !== undefined) test("Host codex 内置目录为空时只在所属行展示与重试", async () => {
  await verifyCatalog(JSON.parse(codex), "codex", "empty model catalog", "standalone");
});

function checkOpenCodeWarning(root: Element) {
  assert.lengthOf(root.querySelectorAll(".agent-tab-warning"), 1);
  const tab = root.querySelector(".agent-brand-icon--opencode")!.closest("button")!;
  const icon = tab.querySelector(".agent-tab-warning[role=img]")!;
  assert.equal(icon.getAttribute("aria-label"), t.agentConnectionWarning("OpenCode"));
  assert.include(["rgb(134, 95, 23)", "rgb(212, 167, 91)"], getComputedStyle(icon).color);
}

const initial = import.meta.env.VITE_SDABLE_REVIEW_OPENCODE;
const version = import.meta.env.VITE_SDABLE_REVIEW_OPENCODE_VERSION;
const recovered = import.meta.env.VITE_SDABLE_REVIEW_OPENCODE_RECOVERED;
if ([initial, version, recovered].some(value => value !== undefined)) {
  test("Host opencode 内置目录为空时只在所属行展示与重试，版本失败后再次重试恢复", async () => {
    const adapter = "opencode";
    const { view, calls, id } = await verifyCatalog(JSON.parse(initial), adapter, "no account models", "standalone");
    const root = view.container;
    const failed: AgentMetadataCache = JSON.parse(version);
    const warning = failed.connectionLayers?.find(layer => layer.adapter === adapter)?.connectionWarning;
    const versionId = sourceErrorId(failed.modelDiscoveryDiagnostics?.[adapter]?.data);
    assert.ok(versionId);
    assert.notEqual(versionId, id);
    assert.equal(warning?.stage, "runtime");
    assert.equal(sourceErrorId(warning?.diagnostic.data), versionId);
    assert.equal(failed.modelDiscovery?.healthy?.state, "ready");
    await view.rerender(<Settings catalog={failed} adapter={adapter} />);
    checkOpenCodeWarning(root);
    const runtime = root.querySelector(".agent-runtime-cards")!.closest(".agent-connection-table__row")!;
    assert.lengthOf(root.querySelectorAll(".error-projection"), 1);
    assert.include(runtime.textContent ?? "", versionId);
    assert.notInclude(root.textContent ?? "", id);
    await userEvent.click(runtime.querySelector<HTMLButtonElement>(".error-copy button")!);
    await vi.waitFor(async () => {
      const clipboard = vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "";
      const copy = JSON.parse(clipboard);
      assert.equal(copy.errorId, versionId);
      assert.include(clipboard, "fixture version refused");
      const { context } = JSON.parse(copy.diagnosticData);
      assert.equal(context.agent, adapter);
      assert.equal(context.runtime, "opencode-cli");
      assert.equal(context.agentConnectionStage, "runtime");
      assert.equal(context.discoveryPhase, "version");
    });
    const retries = () => [...root.querySelectorAll(".agent-connection-table button")].filter(button => button.textContent === t.retry);
    const refresh = ["refresh_agent_models", { adapter }];
    assert.deepEqual(calls, [refresh]);
    assert.lengthOf(retries(), 1);
    await userEvent.click(retries()[0]!);
    await vi.waitFor(() => assert.deepEqual(calls, [refresh, refresh]));
    const ready: AgentMetadataCache = JSON.parse(recovered);
    assert.isTrue(ready.conversationAvailable?.[adapter]);
    assert.equal(ready.modelDiscovery?.[adapter]?.state, "ready");
    const layer = ready.connectionLayers?.find(item => item.adapter === adapter);
    assert.equal(layer?.connection.state, "disconnected");
    assert.equal(layer?.nextAction, "authenticate");
    assert.equal(ready.modelDiscovery?.healthy?.state, "ready");
    await view.rerender(<Settings catalog={ready} adapter={adapter} />);
    const status = root.querySelector(".agent-connection-table__row--connection .agent-requirement-status");
    assert.equal(status?.textContent, t.agentConnectionStateNeedsLogin);
    assert.isNull(root.querySelector(".agent-tab-warning, .error-projection"));
    assert.isEmpty(retries());
    for (const stale of [id, versionId, "no account models", "fixture version refused"]) assert.notInclude(root.textContent ?? "", stale);
    assert.deepEqual(calls, [refresh, refresh]);
    console.log("OpenCode Host snapshots", { id, versionId, calls, recovered: status?.textContent });
  });
}

type InstallSnapshots = { failed: AgentMetadataCache; recovered: AgentMetadataCache; warm: AgentMetadataCache };

async function verifyInstall({ failed, recovered, warm }: InstallSnapshots) {
  const adapter = "claude";
  const calls = host(failed);
  const layer = failed.connectionLayers?.find(item => item.adapter === adapter)!;
  assert.equal(layer.connectorUpdate?.state, "unchecked");
  assert.isNull(layer.connectorUpdate?.detail);
  assert.isNull(layer.connectorUpdate?.diagnostic);
  assert.equal(layer.connectionWarning?.stage, "protocol");
  const id = sourceErrorId(layer.connectionWarning?.diagnostic.data);
  assert.ok(id);
  const view = await render(<Settings catalog={failed} adapter={adapter} />);
  const root = view.container;
  const row = root.querySelector(".agent-connection-table__row--connection")!;
  const component = root.querySelector(".agent-connection-table__row--component")!;
  assert.ok(root.querySelector(".agent-console__tabs .active .agent-tab-warning[role=img]"));
  assert.include(row.textContent ?? "", id);
  assert.notInclude(component.textContent ?? "", "controlled upgrade refusal");
  assert.equal(document.querySelectorAll(".error-projection").length, 1);
  assert.isNull(document.querySelector("dialog[open], .agent-connection-operation"));
  await userEvent.click(row.querySelector<HTMLButtonElement>(".error-copy button")!);
  await vi.waitFor(async () => {
    const clipboard = vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "";
    assert.equal(JSON.parse(clipboard).errorId, id);
    assert.include(clipboard, "controlled upgrade refusal");
  });
  const reconnect = [...row.querySelectorAll("button")].find(button => button.textContent === t.retry || button.textContent === t.agentConnectionActionConnect);
  assert.ok(reconnect);
  await userEvent.click(reconnect);
  await vi.waitFor(() => assert.deepEqual(calls, [["prepare_agent_target", { adapter }]]));
  for (const catalog of [recovered, warm]) {
    if (catalog === warm) await expect(warmAgentSession("warm-session", "zh-CN")).rejects.toMatchObject({ data: { errorId: "warm-only" } });
    await view.rerender(<Settings catalog={catalog} adapter={adapter} />);
    await vi.waitFor(() => assert.ok(row.querySelector(".agent-connection-actions__status--ready")));
    assert.isNull(root.querySelector(".active .agent-tab-warning, .error-projection, .agent-connection-operation"));
    assert.notInclude(root.textContent ?? "", id);
    assert.notInclude(root.textContent ?? "", "controlled upgrade refusal");
    assert.notInclude(root.textContent ?? "", "controlled warmup refusal");
  }
}

test("升级验证拒绝后同页重连清除警告，单独预热失败不触发 Tab 警告", async () => {
  const adapter = "claude";
  const definition = agentDefinitionFixture({ adapter, name: "Claude", mode: "conversational", connectionProtocol: { kind: "acp", delivery: "managed" },
    runtimeOptions: [{ id: "system", label: "CLI", runtimeContract: "acp" }] });
  const detail = "controlled upgrade refusal";
  function snapshot(failed: boolean): AgentMetadataCache {
    const layers = agentConnectionLayersFixture({ adapter, nextAction: failed ? "connect" : "none",
      connectorUpdate: agentConnectorUpdateFixture({ adapter, state: "unchecked" }) });
    if (failed) {
      layers.connectionWarning = { stage: "protocol", detail, diagnostic: { code: 40501, message: detail, data: { errorId: "upgrade-id", technicalDetail: detail } } };
      layers.connection = { state: "failed", version: null, detail };
    }
    return { configurationRevision: "1", definitions: [definition], entries: {}, connectionLayers: [layers] };
  }
  await verifyInstall({ failed: snapshot(true), recovered: snapshot(false), warm: snapshot(false) });
});

const install = import.meta.env.VITE_SDABLE_REVIEW_INSTALL;
if (install !== undefined) test("Host INSTALL 同页升级握手失败、重连和单独预热失败", () => verifyInstall(JSON.parse(install)));
