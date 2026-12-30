import { beforeEach, afterEach, assert, onTestFinished, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AgentIntentsPanel } from "./AgentIntentsPanel";
import { useAgentIntents } from "./useAgentIntents";
import { AgentConnectionsPanel } from "./AgentConnectionsPanel";
import { useApplicationAgents } from "./useApplicationAgents";
import { useProjectEntryAgentActions } from "../projects/useProjectEntryAgentActions";
import { applicationStore } from "../../state/application/applicationStore";
import { locales } from "../../i18n/locales";
import { errorReporter } from "../../lib/errorReporting";
import { AppResponseError } from "../../lib/errors";
import type { AgentConnectionLayers, AgentMetadataCache } from "../../types/session";
import { agentConfigurationFixture, agentConnectionLayersFixture, agentDefinitionFixture } from "../../../../../quality/fixtures/data/domain-data";
import "../../styles/app.scss";

const t = locales["zh-CN"];
const cursor = agentDefinitionFixture({ adapter: "cursor", name: "Cursor", mode: "conversational",
  runtimeOptions: [{ id: "cursor-sdk", label: "Cursor SDK", runtimeContract: "cursor-sdk" }],
  authenticationOptions: [{ id: "account", label: "Account", credentialKind: "account", interaction: "login" }],
  connectionProtocol: { kind: "officialSdk", delivery: "native" }, refreshAfterLoginFailure: true });
const local = agentDefinitionFixture({ adapter: "local", name: "Local", mode: "conversational",
  runtimeOptions: [{ id: "custom-acp", label: "ACP", runtimeContract: "custom-acp" }],
  authenticationOptions: [{ id: "provider", label: "Credentials", credentialKind: "providerCredentials", interaction: "providerConfiguration" }],
  connectionProtocol: { kind: "acp", delivery: "native" } });
const disconnected = { state: "disconnected", detail: null, version: null };
const changed = () => emit("sdable-agent-catalog-changed", null);

beforeEach(() => {
  const copy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  return () => { copy.mockRestore(); };
});

afterEach(async () => {
  await cleanup();
  clearMocks();
  applicationStore.setState(applicationStore.getInitialState(), true);
});

function Settings({ openNode, intents = false, initialAdapter = "cursor" }: { openNode: () => void; intents?: boolean; initialAdapter?: string }) {
  const scope = { desktop: true, settingsOpen: true, t, setChatSurface: () => {} };
  const actions = useProjectEntryAgentActions(scope);
  const { agentConfiguration, agentMetadata, agentSettingsError } = useApplicationAgents({ desktop: true, unknownError: t.unknownError });
  const intentState = useAgentIntents(intents, agentMetadata, t.unknownError);
  return <><AgentConnectionsPanel configuration={agentConfiguration} definitions={agentMetadata.definitions} initialAdapter={initialAdapter}
    connectionLayers={agentMetadata.connectionLayers ?? []} error={agentSettingsError} metadataEntries={agentMetadata.entries}
    connectionStatesByAdapter={agentMetadata.connectionStates ?? {}} connectionDetailsByAdapter={agentMetadata.connectionDetails ?? {}}
    modelDiscovery={agentMetadata.modelDiscovery} modelDiscoveryDiagnostics={agentMetadata.modelDiscoveryDiagnostics} t={t}
    onRetryModels={actions.retryAgentModels} onConnect={actions.connectAgent} onRunLogin={actions.openAgentLogin} onUseSystem={actions.resetAgentExecutable}
    onOpenAuthConfiguration={actions.openAgentCredentialConfiguration} onSaveApiKey={actions.saveApiKey}
    onRemoveApiKey={actions.removeApiKey} onAuthenticationChange={actions.changeAgentAuthentication}
    onUseCodexApp={actions.selectCodexAppRuntime} onOpenRuntimeSettings={openNode} />
    {intents && <AgentIntentsPanel state={intentState} metadata={agentMetadata} locale="zh-CN" t={t} onRetryModels={actions.retryAgentModels} />}</>;
}

function button(root: ParentNode, label: string) {
  const item = [...root.querySelectorAll("button")].find(b => b.textContent?.trim() === label || b.getAttribute("aria-label") === label);
  assert.ok(item, "Missing " + label);
  return item;
}

function hostFor(initial: AgentConnectionLayers) {
  const model: Pick<AgentMetadataCache, "modelDiscovery" | "modelDiscoveryDiagnostics"> = {};
  const host = {
    definitions: [cursor, local],
    config: agentConfigurationFixture({ revision: "1" }),
    layers: initial,
    model,
    reads: [] as string[],
    requests: [] as string[],
    openNode: vi.fn(),
    invoke: async (command: string, args: unknown): Promise<unknown> => { throw new Error(JSON.stringify({ command, args })); },
  };
  mockIPC((command, args) => {
    if (command === "get_agent_intents") return {
      configuration: { revision: "1", intents: {}, subagentModelPreference: "balanced", defaultSelections: [
        { agent: "local", model: "saved-model", reasoningEffort: null, serviceTier: "", managedExecutionPermission: null }] },
      defaultStatuses: [], intentStatuses: {}, permissionModes: {},
    };
    if (command === "list_projects") return [];
    if (command === "get_agent_configuration") return host.config;
    if (command === "get_agent_catalog") {
      host.reads.push(host.config.revision!);
      return structuredClone({ configurationRevision: host.config.revision, entries: {}, definitions: host.definitions,
        connectionLayers: [host.layers], ...host.model });
    }
    if (command === "discover_agent_connection_sources") return null;
    host.requests.push(command);
    return host.invoke(command, args);
  }, { shouldMockEvents: true });
  return host;
}

function failure(stage: "runtime" | "authentication", id: string, detail: string) {
  const context = { agent: stage === "runtime" ? "local" : "cursor", runtime: stage === "runtime" ? "custom-acp" : "cursor-sdk", agentConnectionStage: stage };
  return { stage, detail, diagnostic: { code: 40501, message: detail, data: { errorId: id, context, technicalDetail: detail } } };
}

test("设置不关闭时自定义 ACP 保存发布新版本，处理提前目录事件、失败、修复、重连及再次编辑", async () => {
  const host = hostFor(agentConnectionLayersFixture({ adapter: "local", runtimeSelection: "custom-acp", nextAction: "none" }));
  const custom = { id: "local", name: "Local", program: "/ok", args: ["--acp"], env: { TEST: "1" } };
  host.config.customAgents = [custom];
  const writes: unknown[] = [];
  host.invoke = async (command, args) => {
    if (command === "set_custom_agents") {
      writes.push(args);
      const revision = String(writes.length + 1);
      const program = writes.length === 1 ? "/bad" : "/ok";
      host.config = agentConfigurationFixture({ revision, customAgents: [{ ...custom, program }] });
      host.layers = { ...host.layers, connection: disconnected, nextAction: "connect", connectionWarning: null };
      await changed();
      await vi.waitFor(() => assert.include(host.reads, revision));
      return host.config;
    }
    assert.equal(command, "prepare_agent_target");
    assert.deepEqual(args, { adapter: "local" });
    if (host.config.customAgents[0]?.program === "/bad") {
      const warning = failure("runtime", "bad-program", "could not start /bad");
      host.layers = { ...host.layers, connectionWarning: warning, connection: { ...disconnected, state: "failed" } };
      await changed();
      throw warning.diagnostic;
    }
    host.layers = { ...host.layers, connection: { ...disconnected, state: "connected" }, nextAction: "none" };
    await changed();
    return "connected";
  };
  const { container: root } = await render(<Settings openNode={host.openNode} />);
  await vi.waitFor(() => assert.ok(root.querySelector(".agent-brand-icon--local")));
  await userEvent.click(root.querySelector(".agent-brand-icon--local")!.closest("button")!);
  const ready = () => root.querySelector(".agent-connection-actions__status--ready");
  assert.ok(ready());
  async function edit(previous: string, program?: string) {
    await userEvent.click(button(root, t.agentOpenConfiguration));
    const dialog = document.querySelector(".custom-agents-dialog__surface")!;
    await userEvent.click(button(dialog, t.edit));
    const input = dialog.querySelectorAll("input")[2]!;
    assert.equal(input.value, previous);
    if (!program) return;
    await userEvent.fill(input, program);
    await userEvent.click(button(dialog, t.save));
    const revision = String(writes.length + 1);
    await vi.waitFor(() => {
      const state = applicationStore.getState();
      assert.equal(state.agentConfiguration?.revision, revision);
      assert.equal(state.agentCatalog.configurationRevision, revision);
      assert.isAtLeast(host.reads.filter(r => r === revision).length, 2);
    });
    await userEvent.click(button(dialog, t.close));
    assert.isNull(ready());
  }
  await edit("/ok", "/bad");
  await userEvent.click(button(root, t.agentRecheckAfterConfiguration));
  await vi.waitFor(() => assert.include(root.textContent ?? "", "could not start /bad"));
  assert.isNull(ready());
  await edit("/bad", "/ok");
  await userEvent.click(button(root, t.agentRecheckAfterConfiguration));
  await vi.waitFor(() => assert.ok(ready()));
  assert.isNull(root.querySelector(".agent-tab-warning"));
  await edit("/ok");
  assert.deepEqual(writes, ["/bad", "/ok"].map((program, index) => ({
    expectedRevision: String(index + 1), customAgents: [{ ...custom, program }],
  })));
});

for (const upgrade of [false, true]) {
  test((upgrade ? "旧 CLI 重选 SDK" : "首次 Cursor") + " 无入口时配置 Node，只复查 SDK 后才登录", async () => {
    const host = hostFor(agentConnectionLayersFixture({
      adapter: "cursor", runtimeSelection: upgrade ? "cursor-cli" : "cursor-sdk", nextAction: upgrade ? "runtime" : "node",
      node: { state: "missing", version: null, detail: "missing node" }, connection: disconnected,
      install: { state: "notRequired", detail: null, version: null },
      availability: { state: "missing", repair: upgrade ? "selection" : null, detail: null,
        options: [{ id: "cursor-sdk", label: "Cursor SDK", checked: true, available: false, detail: null, version: null }] },
      authentication: { state: "missing", detail: null, methods: [] },
    }));
    if (upgrade) host.config.runtimeSelections.cursor = "cursor-cli";
    const probes: unknown[] = [];
    host.invoke = async (command, args) => {
      if (command === "use_system_agent_executable") {
        assert.deepEqual(args, { adapter: "cursor" });
        host.config = agentConfigurationFixture({ revision: "2", runtimeSelections: { cursor: "cursor-sdk" } });
        host.layers = { ...host.layers, runtimeSelection: "cursor-sdk", nextAction: "node",
          availability: { ...host.layers.availability, repair: null } };
        return host.config;
      }
      assert.equal(command, "check_agent_runtime");
      probes.push(args);
      host.layers = { ...host.layers, nextAction: "authenticate", availability: { ...host.layers.availability,
        state: "available", options: host.layers.availability.options.map(item => ({ ...item, available: true })) } };
      return null;
    };
    const { container: root } = await render(<Settings openNode={host.openNode} />);
    await vi.waitFor(() => assert.ok(root.querySelector(".agent-runtime-card")));
    if (upgrade) {
      assert.include(root.textContent ?? "", t.agentRuntimeRepairSelection);
      await userEvent.click(button(root, "Cursor SDK"));
    }
    await vi.waitFor(() => assert.ok(button(root, t.agentConfigureNode)));
    const beforeProbe = () => {
      assert.notMatch(root.textContent ?? "", /CLI|安装|登录/);
      if (!upgrade) {
        assert.isNull(root.querySelector(".agent-connection-table__group, .agent-connection-table__row--connection"));
        assert.equal(root.querySelectorAll(".agent-connection-table__row").length, 1);
        assert.isNull(root.querySelector(".agent-tab-warning"));
      }
    };
    beforeProbe();
    await userEvent.click(button(root, t.agentConfigureNode));
    assert.equal(host.openNode.mock.calls.length, 1);
    host.layers = { ...host.layers, nextAction: "runtime", node: { state: "ready", version: "24", detail: null } };
    await changed();
    await vi.waitFor(() => assert.notInclude(root.textContent ?? "", t.agentConfigureNode));
    beforeProbe();
    await userEvent.click(button(root, t.agentRuntimeSourceRefresh("Cursor SDK")));
    await vi.waitFor(() => assert.ok(button(root, t.agentConnectionActionLogin)));
    assert.deepEqual(probes, [{ adapter: "cursor", optionId: "cursor-sdk" }]);
    assert.deepEqual(host.requests, upgrade ? ["use_system_agent_executable", "check_agent_runtime"] : ["check_agent_runtime"]);
  });
}

test("登录启动与账户输出错误均在认证行展示原始诊断，刷新恢复，独立存储错误全局上报", async () => {
  const host = hostFor(agentConnectionLayersFixture({ adapter: "cursor", runtimeSelection: "cursor-sdk", nextAction: "authenticate",
    availability: { state: "available", repair: null, detail: null, options: [{ id: "cursor-sdk", label: "Cursor SDK", available: true, version: "2", detail: null }] },
    authentication: { state: "missing", detail: null, methods: [] }, connection: disconnected }));
  const reported: string[] = [];
  const stop = errorReporter.subscribe(({ error }) => {
    if (error instanceof AppResponseError && error.diagnostic.errorId) reported.push(error.diagnostic.errorId);
  });
  host.invoke = async command => {
    if (host.requests.length === 4) throw { code: 40501, message: "store", data: { errorId: "auth-store" } };
    const login = command === "run_agent_login";
    const ready = host.requests.length === 3;
    const detail = login ? "login spawn failed" : "invalid account output";
    const diagnostic = ready ? null : failure("authentication", login ? "login-start" : "account-output", detail).diagnostic;
    const status = { authenticationId: "account", state: ready ? "ready" as const : "error" as const, detail: ready ? null : detail, account: null };
    host.layers = { ...host.layers, authentication: { state: status.state, detail: status.detail, diagnostic, methods: [], options: [status] },
      nextAction: ready ? "none" : "authenticate", connection: ready ? { ...disconnected, state: "connected" } : disconnected };
    host.model = { modelDiscovery: { cursor: { state: ready ? "ready" : "authenticationRequired", detail: status.detail } } };
    await changed();
    if (diagnostic) throw diagnostic;
    return status;
  };
  try {
    const { container: root } = await render(<Settings openNode={host.openNode} />);
    await vi.waitFor(() => assert.ok(root.querySelector(".agent-auth-option")));
    for (const [action, id, detail] of [[t.agentConnectionActionLogin, "login-start", "login spawn failed"],
      [t.agentRefreshAuthentication, "account-output", "invalid account output"]] as const) {
      await userEvent.click(button(root, action));
      await vi.waitFor(() => assert.equal(root.querySelector(".agent-auth-option .error-projection__summary")?.textContent, detail));
      assert.equal(root.querySelectorAll(".error-projection").length, 1);
      assert.equal(root.querySelectorAll(".error-copy").length, 1);
      assert.equal(root.textContent?.split(t.agentAuthenticationCheckFailed).length, 2);
      assert.isFalse(button(root, action).disabled);
      assert.isNull(root.querySelector(".agent-tab-warning, .agent-model-selection__status"));
      await userEvent.click(root.querySelector<HTMLButtonElement>(".agent-auth-option .error-copy button")!);
      await vi.waitFor(async () => {
        const projection = JSON.parse(vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "");
        assert.equal(projection.errorId, id);
        const data = JSON.parse(projection.diagnosticData);
        assert.equal(data.technicalDetail, detail);
        assert.deepEqual(data.context, { agent: "cursor", runtime: "cursor-sdk", agentConnectionStage: "authentication" });
      });
    }
    assert.deepEqual(reported, []);
    await userEvent.click(button(root, t.agentRefreshAuthentication));
    await vi.waitFor(() => assert.ok(root.querySelector(".agent-connection-actions__status--ready")));
    assert.isNull(root.querySelector(".error-projection"));
    await userEvent.click(button(root, t.agentRefreshAuthentication));
    await vi.waitFor(() => assert.deepEqual(reported, ["auth-store"]));
    assert.deepEqual(host.requests, ["run_agent_login", ...Array(3).fill("refresh_agent_account_authentication")]);
  } finally { stop(); }
});

for (const outcome of ["R1", "R2-early", "R2-silent", "concurrent"] as const) {
  test("自定义保存报错后保留草稿和原诊断，按实际版本继续 " + outcome, async () => {
    const host = hostFor(agentConnectionLayersFixture({ adapter: "local", runtimeSelection: "custom-acp", nextAction: "none" }));
    const original = { id: "local", name: "Local", program: "/old", args: ["--acp"], env: { A: "1" } };
    const other = { ...original, id: "other", program: "/concurrent" };
    host.config.customAgents = [original];
    const id = "storage-" + outcome;
    const writes: unknown[] = [], verified: string[] = [];
    const reported: string[] = [];
    const stop = errorReporter.subscribe(({ error, id: reportId }) => {
      if (error instanceof AppResponseError && error.diagnostic.errorId === id) reported.push(reportId);
    });
    host.invoke = async (command, args) => {
      if (command === "prepare_agent_target") {
        verified.push(host.config.customAgents.find(agent => agent.id === "local")!.program);
        host.layers = { ...host.layers, nextAction: "none", connection: { ...disconnected, state: "connected" } };
        return "connected";
      }
      assert.equal(command, "set_custom_agents");
      writes.push(args);
      host.layers = { ...host.layers, connection: disconnected, nextAction: "connect" };
      if (writes.length === 1) {
        if (outcome !== "R1") {
          const program = outcome === "concurrent" ? "/peer" : "/attempt";
          host.config = agentConfigurationFixture({ revision: "2", customAgents: [other, { ...original, program }] });
        }
        if (outcome === "R2-early") {
          await changed();
          await vi.waitFor(() => assert.include(host.reads, "2"));
        }
        throw { code: 40501, message: "write rejected", data: { errorId: id, technicalDetail: "metadata sync failed" } };
      }
      host.config = agentConfigurationFixture({ revision: outcome === "R1" ? "2" : "3",
        customAgents: [...(outcome === "R1" ? [] : [other]), { ...original, program: "/fixed" }] });
      return host.config;
    };
    try {
      const { container: root } = await render(<Settings openNode={host.openNode} />);
      await vi.waitFor(() => assert.ok(root.querySelector(".agent-brand-icon--local")));
      await userEvent.click(root.querySelector(".agent-brand-icon--local")!.closest("button")!);
      assert.ok(root.querySelector(".agent-connection-actions__status--ready"));
      await userEvent.click(button(root, t.agentOpenConfiguration));
      const dialog = document.querySelector(".custom-agents-dialog__surface")!;
      await userEvent.click(button(dialog, t.edit));
      const program = () => dialog.querySelectorAll("input")[2]!;
      await userEvent.fill(program(), "/attempt");
      await userEvent.click(button(dialog, t.save));
      await vi.waitFor(() => assert.ok(dialog.querySelector(".error-projection")));
      assert.equal(program().value, "/attempt");
      await userEvent.click(dialog.querySelector<HTMLButtonElement>(".error-copy button")!);
      await vi.waitFor(async () => {
        const copied = JSON.parse(vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "");
        assert.equal(copied.errorId, id);
        assert.equal(copied.technicalDetail, "metadata sync failed");
      });
      assert.equal(reported.length, 1);
      const revision = outcome === "R1" ? "1" : "2";
      await vi.waitFor(() => {
        const { agentConfiguration, agentCatalog } = applicationStore.getState();
        assert.equal(agentConfiguration?.revision, revision);
        assert.equal(agentCatalog.configurationRevision, revision);
        assert.equal(agentCatalog.connectionLayers?.[0]?.connection.state, "disconnected");
      });
      assert.isNull(root.querySelector(".agent-connection-actions__status--ready"));
      if (outcome === "concurrent") {
        assert.isTrue(button(dialog, t.save).disabled);
        await userEvent.click(button(dialog, t.cancel));
        await userEvent.click(button([...dialog.querySelectorAll("li")].find(item => item.textContent?.includes("/peer"))!, t.edit));
        assert.equal(program().value, "/peer");
      }
      await userEvent.fill(program(), "/fixed");
      await userEvent.click(button(dialog, t.save));
      assert.equal(writes.length, 2);
      assert.deepEqual(writes[1], { expectedRevision: revision,
        customAgents: [...(outcome === "R1" ? [] : [other]), { ...original, program: "/fixed" }] });
      await vi.waitFor(() => assert.isNull(dialog.querySelector(".error-projection")));
      await userEvent.click(button(dialog, t.close));
      assert.isNull(root.querySelector(".agent-connection-actions__status--ready"));
      await userEvent.click(button(root, t.agentRecheckAfterConfiguration));
      await vi.waitFor(() => assert.ok(root.querySelector(".agent-connection-actions__status--ready")));
      assert.deepEqual(verified, ["/fixed"]);
    } finally {
      stop();
      for (const reportId of reported) errorReporter.dismiss(reportId);
    }
  });
}

test.each(["success", "late-failure"])("仅目录二次握手失败时只在所属连接行展示并复查目录，独立故障仍可见 %s", async outcome => {
  const host = hostFor(agentConnectionLayersFixture({ adapter: "local", runtimeSelection: "custom-acp", nextAction: "none" }));
  const reported: string[] = [];
  const stop = errorReporter.subscribe(({ error }) => {
    if (error instanceof AppResponseError && error.diagnostic.errorId?.startsWith("handshake-")) reported.push(error.diagnostic.errorId);
  });
  function handshake(id: string) {
    const diagnostic = { code: 40501, message: "second handshake", data: { errorId: id,
      context: { agent: "local", runtime: "custom-acp", agentConnectionStage: "protocol" } } };
    host.layers.connectionWarning = { stage: "protocol", detail: "second handshake", diagnostic };
    host.model = { modelDiscovery: { local: { state: "failed", detail: "second handshake" } }, modelDiscoveryDiagnostics: { local: diagnostic } };
    return diagnostic;
  }
  handshake("handshake-first");
  host.invoke = async (command, args) => {
    assert.equal(command, "refresh_agent_models");
    assert.deepEqual(args, { adapter: "local" });
    if (host.requests.length === 1) throw handshake("handshake-next");
    const late = host.layers.connectionWarning?.diagnostic;
    host.layers.connectionWarning = null;
    host.model = { modelDiscovery: { local: { state: "ready", detail: null } } };
    await changed();
    if (outcome === "late-failure") throw late;
  };
  try {
    const { container: root } = await render(<Settings openNode={host.openNode} intents />);
    await vi.waitFor(() => assert.include(root.querySelector(".agent-intents__default-row")?.textContent ?? "", "saved-model"));
    const tab = root.querySelector(".agent-brand-icon--local")!.closest("button")!;
    assert.equal(root.querySelectorAll(".agent-tab-warning").length, 1);
    assert.ok(tab.querySelector('[role=img][aria-label*="Local"]'));
    assert.isNull(root.querySelector(".error-projection"));
    await userEvent.click(tab);
    const row = root.querySelector(".agent-connection-table__row--connection")!;
    for (const id of ["handshake-first", "handshake-next"]) {
      await vi.waitFor(() => assert.include(row.textContent ?? "", id));
      assert.equal(root.querySelectorAll(".error-projection").length, 1);
      assert.isNull(root.querySelector(".agent-model-selection__status"));
      await userEvent.click(button(row, t.retry));
    }
    await vi.waitFor(() => {
      assert.isUndefined(applicationStore.getState().agentFeedback.operations.local);
      assert.isNull(applicationStore.getState().agentFeedback.settingsError);
      assert.isNull(root.querySelector(".agent-tab-warning, .error-projection"));
    });
    assert.deepEqual(host.requests, ["refresh_agent_models", "refresh_agent_models"]);
    assert.deepEqual(reported, []);
    handshake("handshake-independent");
    host.model.modelDiscoveryDiagnostics = { local: { code: 40501, message: "other", data: { errorId: "independent" } } };
    await changed();
    await vi.waitFor(() => assert.equal(root.querySelectorAll(".agent-connections .error-projection").length, 2));
  } finally { stop(); }
});

for (const target of ["cursor-sdk", "codex-app", "api-key"] as const) {
  test.each(["R1", "R2-early", "R2-silent", "R2-other"])("选择 " + target + " 后验证写入失败，按实际修订恢复并继续 %s", async outcome => {
    const auth = target === "api-key";
    const sdk = target === "cursor-sdk";
    const adapter = sdk ? "cursor" : "codex";
    const original = sdk ? "cursor-cli" : "codex-cli";
    const codex = agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational",
      runtimeOptions: [{ id: "codex-cli", label: "CLI", runtimeContract: "codex-app-server-acp" },
        { id: "codex-app", label: "App", runtimeContract: "codex-app-server-acp" }],
      authenticationOptions: [...cursor.authenticationOptions, { id: "api-key", label: "API Key", credentialKind: "apiKey", interaction: "secretEditor" }] });
    const host = hostFor(agentConnectionLayersFixture({ adapter, runtimeSelection: original, authenticationSelection: "account",
      nextAction: sdk ? "runtime" : "none", connection: sdk ? disconnected : { ...disconnected, state: "connected" },
      availability: { state: sdk ? "unavailable" : "available", repair: sdk ? "selection" : null, detail: null,
        options: (sdk ? cursor : codex).runtimeOptions.map(option => ({ ...option, available: true, version: "1", detail: null })) },
      authentication: { state: "ready", detail: "old-account", methods: [], options: [
        { authenticationId: "account", state: "ready", detail: "old-account", account: "old-account" }] } }));
    host.definitions = [cursor, codex];
    host.config.runtimeSelections[adapter] = original;
    host.config.authenticationSelections[adapter] = "account";
    const id = [target, outcome].join("-");
    const reports: string[] = [];
    const stop = errorReporter.subscribe(({ error, id: reportId }) => {
      if (error instanceof AppResponseError && error.diagnostic.errorId === id) reports.push(reportId);
    });
    onTestFinished(() => {
      stop();
      for (const reportId of reports) errorReporter.dismiss(reportId);
    });
    const commandName = auth ? "set_agent_authentication_selection" : sdk ? "use_system_agent_executable" : "use_codex_app_executable";
    host.invoke = async (command, args) => {
      if (command === "prepare_agent_target") return "authenticationRequired";
      assert.equal(command, commandName);
      if (auth) assert.deepEqual(args, { adapter, authenticationId: target });
      if (outcome === "R2-other" && host.requests.length === 1) {
        host.config = { ...host.config, revision: "2", runtimeSelections: { ...host.config.runtimeSelections, local: "custom-acp" } };
      } else if (outcome !== "R1" || host.requests.length > 1) {
        host.config = agentConfigurationFixture({ revision: outcome === "R2-other" ? "3" : "2", runtimeSelections: { ...host.config.runtimeSelections, [adapter]: auth ? original : target },
          authenticationSelections: { [adapter]: auth ? target : "account" } });
        host.layers = { ...host.layers, runtimeSelection: auth ? original : target, authenticationSelection: auth ? target : "account",
          authentication: { state: "missing", detail: null, methods: [] }, availability: { ...host.layers.availability, state: "available", repair: null },
          nextAction: auth ? "authenticate" : "connect", connection: disconnected };
        if (outcome === "R2-early") {
          await changed();
          await vi.waitFor(() => assert.include(host.reads, "2"));
        }
      }
      if (host.requests.length === 1) throw { code: 40501, message: "verification write denied", data: { errorId: id, technicalDetail: "metadata write refused" } };
      return host.config;
    };
    const { container: root } = await render(<Settings openNode={host.openNode} initialAdapter={adapter} />);
    const targetButton = () => auth ? root.querySelectorAll<HTMLInputElement>('input[type="radio"]')[1]! : button(root, sdk ? "Cursor SDK" : "App");
    const select = async () => {
      await userEvent.click(targetButton());
      if (!sdk) await userEvent.click(button(document, t.agentSelectionConfirm));
    };
    await vi.waitFor(() => assert.include(root.textContent ?? "", "old-account"));
    const before = host.reads.length;
    await select();
    const committed = outcome === "R2-early" || outcome === "R2-silent";
    await vi.waitFor(() => {
      const { agentConfiguration, agentCatalog } = applicationStore.getState();
      assert.equal(agentConfiguration?.revision, outcome === "R1" ? "1" : "2");
      assert.equal(agentCatalog.configurationRevision, agentConfiguration?.revision);
      assert.isAbove(host.reads.length, before);
    });
    const row = root.querySelector(auth ? ".agent-connection-table__group" : ".agent-connection-table__row")!;
    await vi.waitFor(() => assert.include(row.textContent ?? "", id));
    await userEvent.click(row.querySelector<HTMLButtonElement>(".error-copy button")!);
    await vi.waitFor(async () => assert.equal(JSON.parse(vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "").errorId, id));
    assert.lengthOf(reports, 1);
    const selected = () => auth ? root.querySelectorAll<HTMLInputElement>('input[type="radio"]')[1]!.checked : targetButton().getAttribute("aria-pressed") === "true";
    assert.equal(selected(), committed);
    if (!committed) {
      assert.include(root.textContent ?? "", "old-account");
      await select();
      await vi.waitFor(() => assert.isNull(row.querySelector(".error-projection")));
    }
    await vi.waitFor(() => assert.isTrue(selected()));
    if (outcome === "R2-other") {
      assert.equal(applicationStore.getState().agentConfiguration?.runtimeSelections.local, "custom-acp");
      assert.equal(applicationStore.getState().agentCatalog.configurationRevision, "3");
    }
    assert.notInclude(root.textContent ?? "", "old-account");
    assert.isNull(root.querySelector(".agent-connection-actions__status--ready"));
    if (auth) await userEvent.fill(root.querySelector<HTMLInputElement>('input[type="password"]')!, "new-key");
    else await userEvent.click(button(root, t.agentConnectionActionConnect));
    assert.deepEqual(host.requests, [...Array(committed ? 1 : 2).fill(commandName), ...(auth ? [] : ["prepare_agent_target"])]);
  });
}
