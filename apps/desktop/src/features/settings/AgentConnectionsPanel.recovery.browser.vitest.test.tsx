import { beforeEach, afterEach, assert, onTestFinished, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import type { ComponentProps } from "react";
import { useProjectEntryAgentActions } from "../projects/useProjectEntryAgentActions";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationAgents } from "./useApplicationAgents";
import { CustomAgentsDialog } from "./CustomAgentsDialog";
import { AgentConnectionsPanel } from "./AgentConnectionsPanel";
import { locales } from "../../i18n/locales";
import { refreshAgentModels } from "../../lib/desktop";
import { errorReporter } from "../../lib/errorReporting";
import { AppResponseError, sourceErrorId } from "../../lib/errors";
import type { AgentConnectionLayers, AgentMetadataCache } from "../../types/session";
import { agentConfigurationFixture, agentConnectionLayersFixture, agentDefinitionFixture } from "../../../../../quality/fixtures/data/domain-data";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import "./SettingsGroup.scss";

const t = locales["zh-CN"];
const cursor = agentDefinitionFixture({ adapter: "cursor", name: "Cursor", mode: "conversational",
  runtimeOptions: [{ id: "cursor-sdk", label: "SDK", runtimeContract: "cursor-sdk" }],
  connectionProtocol: { kind: "officialSdk", delivery: "native" } });
const viewport = { width: window.innerWidth, height: window.innerHeight };
beforeEach(() => {
  const copy = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  return () => { copy.mockRestore(); };
});

afterEach(async () => { await cleanup(); clearMocks(); applicationStore.setState(applicationStore.getInitialState(), true); await page.viewport(viewport.width, viewport.height); });

function button(root: ParentNode, label: string) {
  const found = [...root.querySelectorAll("button")].find(item => item.textContent?.trim() === label || item.getAttribute("aria-label") === label);
  assert.ok(found, "Missing " + label);
  return found;
}

function panel(layers: AgentConnectionLayers, props: Partial<ComponentProps<typeof AgentConnectionsPanel>> = {}) {
  return <AgentConnectionsPanel configuration={agentConfigurationFixture()} definitions={[cursor]} initialAdapter={layers.adapter}
    connectionLayers={[layers]} error={null} connectionStatesByAdapter={{}} connectionDetailsByAdapter={{}} metadataEntries={{}} t={t}
    onUseSystem={vi.fn()} onUseCodexApp={vi.fn()} onAuthenticationChange={vi.fn()} onConnect={vi.fn()}
    onSaveApiKey={async () => true} onRemoveApiKey={async () => true} onOpenAuthConfiguration={vi.fn()} onRunLogin={async () => null} {...props} />;
}

test("Cursor 原生 SDK 的 Node 入口可恢复，无受管安装", async () => {
  mockIPC(() => null);
  const layers = agentConnectionLayersFixture({ adapter: "cursor", nextAction: "node", runtimeSelection: "cursor-sdk",
    availability: { state: "available", repair: null, detail: null, options: [{ id: "cursor-sdk", label: "SDK", version: "1", available: true, detail: null }] },
    install: { state: "notRequired", version: null, detail: null }, connection: { state: "disconnected", detail: null, version: null },
    node: { state: "missing", version: null, detail: "Missing Node" } });
  const onOpenRuntimeSettings = vi.fn(), onConnect = vi.fn();
  const draw = () => panel(layers, { onOpenRuntimeSettings, onConnect });
  const view = await render(draw());
  const root = view.container;
  assert.notInclude(root.textContent ?? "", t.agentConnectorNotInstalled);
  assert.notInclude(root.textContent ?? "", t.agentStepInstall);
  await userEvent.click(button(root, t.agentConfigureNode));
  assert.equal(onOpenRuntimeSettings.mock.calls.length, 1);
  layers.node = { state: "ready", version: "24", detail: null };
  layers.nextAction = "connect";
  await view.rerender(draw());
  await userEvent.click(button(root, t.agentConnectionActionConnect));
  assert.deepEqual(onConnect.mock.calls, [["cursor"]]);
});

test("自定义 ACP 原选择失效时可重选、编辑和复查，待支持只显示状态", async () => {
  const custom = { id: "local", name: "Local", program: "/local/agent", args: ["--acp"], env: { TEST: "1" } };
  const layers = agentConnectionLayersFixture({ adapter: "local", runtimeSelection: "removed", nextAction: "runtime",
    availability: { state: "unavailable", repair: "selection", detail: null, options: [] },
    connection: { state: "disconnected", version: null, detail: null } });
  const onUseSystem = vi.fn(), onConnect = vi.fn(), calls: string[] = [];
  const writes: unknown[] = [];
  mockIPC((command, args) => {
    calls.push(command);
    if (command === "get_agent_catalog") return { configurationRevision: "two", definitions: [], entries: {}, connectionLayers: [layers] };
    if (command === "set_custom_agents") {
      writes.push(args);
      return agentConfigurationFixture({ revision: "two", customAgents: [custom] });
    }
    return null;
  });
  const draw = () => panel(layers, { initialAdapter: "cursor", onUseSystem, onConnect,
    configuration: agentConfigurationFixture({ revision: "one", customAgents: [custom] }),
    definitions: [cursor, agentDefinitionFixture({ adapter: "local", name: "Local", mode: "conversational",
      runtimeOptions: [{ id: "custom-acp", label: "ACP", runtimeContract: "custom-acp" }],
      authenticationOptions: [{ id: "provider", label: "Credentials", credentialKind: "providerCredentials", interaction: "providerConfiguration" }] }),
      agentDefinitionFixture({ adapter: "later", name: "Later", mode: "configurationOnly" })] });
  const view = await render(draw());
  const root = view.container;
  const pending = root.querySelector<HTMLButtonElement>(".agent-console__tabs button:disabled")!;
  assert.include(pending.textContent ?? "", t.agentPendingSupport);
  await userEvent.click(root.querySelector<HTMLButtonElement>(".agent-brand-icon--local")!.closest("button")!);
  assert.isNull(root.querySelector(".agent-runtime-card__refresh"));
  await userEvent.click(button(root, "ACP"));
  assert.deepEqual(onUseSystem.mock.calls, [["local"]]);
  layers.runtimeSelection = "custom-acp";
  layers.availability = { ...layers.availability, state: "available", repair: null };
  layers.nextAction = "authenticate";
  await view.rerender(draw());
  await userEvent.click(button(root, t.agentRecheckAfterConfiguration));
  assert.deepEqual(onConnect.mock.calls, [["local"]]);
  assert.deepEqual(calls, ["discover_agent_connection_sources"]);
  await userEvent.click(button(root, t.agentOpenConfiguration));
  const dialog = document.querySelector(".custom-agents-dialog__surface")!;
  assert.include(dialog.textContent ?? "", custom.program);
  await userEvent.click(button(dialog, t.edit));
  const [args, env] = Array.from(dialog.querySelectorAll("textarea"));
  assert.equal(args?.value, "--acp");
  assert.equal(env?.value, "TEST=1");
  const program = dialog.querySelectorAll("input")[2]!;
  assert.equal(program.value, custom.program);
  await userEvent.fill(program, "/updated/agent");
  await userEvent.click(button(dialog, t.save));
  assert.deepEqual(writes, [{ expectedRevision: "one", customAgents: [{ ...custom, program: "/updated/agent" }] }]);
});

test("自定义 Agent 更名保留启动参数、环境值与列表顺序，新增不得覆盖相同标识", async () => {
  const custom = { id: "local", name: "Local", program: "/local/agent",
    args: ["--acp", "  a b  ", "", "a\nb"], env: { MODE: "  a=b  ", MULTI: "a\r\nb" } };
  const other = { ...custom, id: "other", name: "Other" };
  const writes: unknown[] = [];
  mockIPC((command, args) => {
    if (command !== "set_custom_agents") return null;
    writes.push(args);
    return agentConfigurationFixture({ revision: "two", customAgents: [custom, other] });
  });
  await render(<CustomAgentsDialog configuration={agentConfigurationFixture({ revision: "one",
    customAgents: [custom, other] })} t={t} onClose={vi.fn()} />);
  const dialog = document.querySelector(".custom-agents-dialog__surface")!;
  await userEvent.click(button(dialog, t.customAgentAdd));
  const [id, name, program] = dialog.querySelectorAll("input");
  await userEvent.fill(name!, "New");
  await userEvent.fill(program!, "/bin/new");
  await userEvent.fill(id!, "local");
  assert.include(dialog.textContent!, t.customAgentDuplicateId);
  assert.isTrue(button(dialog, t.save).disabled);
  await userEvent.fill(id!, "new");
  const env = dialog.querySelectorAll("textarea")[1]!;
  for (const value of ["BROKEN", "=empty", "A=1\nA=2"]) {
    await userEvent.fill(env, value);
    assert.isTrue(button(dialog, t.save).disabled);
    assert.equal(dialog.querySelector('[role="alert"]')?.textContent,
      value.startsWith("A=") ? t.customAgentDuplicateEnv : t.customAgentInvalidEnv);
  }
  await userEvent.fill(env, "A=1");
  assert.isFalse(button(dialog, t.save).disabled);
  assert.isEmpty(writes);
  await userEvent.click(button(dialog, t.cancel));
  await userEvent.click(button(dialog, t.edit));
  await userEvent.fill(dialog.querySelectorAll("input")[1]!, "Updated");
  await userEvent.click(button(dialog, t.save));
  assert.deepEqual(writes, [{ expectedRevision: "one", customAgents: [{ ...custom, name: "Updated" }, other] }]);
});

const codex = agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational",
  runtimeOptions: [{ id: "codex-cli", label: "CLI", runtimeContract: "cli" }, { id: "codex-app", label: "App", runtimeContract: "app" }],
  authenticationOptions: [{ id: "account", label: "Account", credentialKind: "account", interaction: "login" },
    { id: "key", label: "API Key", credentialKind: "apiKey", interaction: "secretEditor" }] });

test("窄设置栏的 Codex 密钥输入框和保存按钮均可操作", async () => {
  mockIPC(() => null);
  await page.viewport(1100, 820);
  const layers = agentConnectionLayersFixture({ adapter: "codex", nextAction: "authenticate",
    connection: { state: "disconnected", detail: null, version: null },
    authentication: { state: "missing", methods: [], detail: null, options: [
      { authenticationId: "key", state: "missing", account: null, detail: null }] } });
  const save = vi.fn(async () => true), connect = vi.fn();
  const view = await render(<div className="settings-frame__pane" style={{ width: 460 }}>
    {panel(layers, { definitions: [codex], configuration: agentConfigurationFixture({ authenticationSelections: { codex: "key" } }),
      onSaveApiKey: save, onConnect: connect })}
  </div>);
  const input = view.container.querySelector<HTMLInputElement>('input[type="password"]')!;
  const row = input.closest(".agent-auth-option")!;
  const pane = view.container.querySelector<HTMLElement>(".settings-frame__pane")!;
  const scroll = pane.querySelector<HTMLElement>(".agent-connection-table-scroll")!;
  assert.equal(pane.scrollWidth, pane.clientWidth);
  assert.isAbove(scroll.scrollWidth, scroll.clientWidth);
  assert.isAtLeast(input.getBoundingClientRect().width, 160);
  assert.isAtMost(row.scrollWidth, row.clientWidth + 1);
  assert.isTrue(button(row, t.save).disabled);
  await userEvent.click(input);
  assert.isAbove(scroll.scrollLeft, 0);
  await userEvent.fill(input, "  ");
  await userEvent.keyboard("{Enter}");
  assert.isEmpty(save.mock.calls);
  await userEvent.fill(input, "fixture-key");
  await userEvent.click(button(row, t.save));
  assert.deepEqual(save.mock.calls, [["codex", "fixture-key"]]);
  assert.isEmpty(connect.mock.calls);
});

test("输入期间回读到旧密钥，保留草稿直到取消并阻止用旧密钥连接", async () => {
  mockIPC(() => null);
  const save = vi.fn(async () => true);
  const draw = (state: "unchecked" | "ready") => panel(agentConnectionLayersFixture({
    adapter: "codex", nextAction: state === "ready" ? "connect" : "authenticate",
    connection: { state: "disconnected", detail: null, version: null },
    authentication: { state: state === "ready" ? "ready" : "unknown", methods: [], detail: null,
      options: [{ authenticationId: "key", state, account: null, detail: null }] },
  }), { definitions: [codex], configuration: agentConfigurationFixture({ authenticationSelections: { codex: "key" } }),
    onSaveApiKey: save });
  const view = await render(draw("unchecked"));
  const input = () => view.container.querySelector<HTMLInputElement>('input[type="password"]');
  await userEvent.fill(input()!, "new-fixture-key");
  await view.rerender(draw("ready"));
  assert.equal(input()?.value, "new-fixture-key");
  assert.isTrue(button(view.container, t.agentConnectionActionConnect).disabled);
  await userEvent.click(button(view.container, t.cancel));
  assert.isEmpty(save.mock.calls);
  assert.isNull(input());
  assert.isFalse(button(view.container, t.agentConnectionActionConnect).disabled);
});

test("同页唯一认证组完成登录、刷新、切换、取消、保存、替换和删除", async () => {
  const calls: string[] = [];
  mockIPC(command => { calls.push(command); return null; });
  const layers = agentConnectionLayersFixture({ adapter: "codex", nextAction: "authenticate",
    connection: { state: "disconnected", detail: null, version: null } });
  const login = vi.fn(async () => null), save = vi.fn(async () => true), remove = vi.fn(async () => true), change = vi.fn();
  const draw = (id: string, ready = false) => {
    layers.authenticationSelection = id;
    layers.authentication = { state: ready ? "ready" : "missing", detail: null, methods: [], options: [
      { authenticationId: id, state: ready ? "ready" : "missing", account: null, detail: null }] };
    return panel(layers, { definitions: [codex], configuration: agentConfigurationFixture({ authenticationSelections: { codex: id } }),
      onRunLogin: login, onAuthenticationChange: change, onSaveApiKey: save, onRemoveApiKey: remove });
  };
  const view = await render(draw("account"));
  const root = view.container;
  const group = root.querySelector(".agent-connection-table [role=radiogroup]")!;
  assert.equal(root.querySelectorAll("[role=radiogroup]").length, 1);
  assert.equal(root.querySelectorAll(".agent-connection-table__group-label").length, 1);
  const [account, key] = Array.from(group.querySelectorAll(".agent-auth-option"));
  assert.ok(account && key);
  assert.equal([...root.querySelectorAll("button")].filter(b => b.textContent === t.agentConnectionActionLogin).length, 1);
  await userEvent.click(button(account, t.agentConnectionActionLogin));
  assert.deepEqual(login.mock.calls, [["codex"]]);
  await view.rerender(draw("account", true));
  await userEvent.click(button(account, t.agentRefreshAuthentication));
  assert.include(calls, "refresh_agent_account_authentication");
  await userEvent.click(key.querySelector("input")!);
  assert.deepEqual(change.mock.calls, [["codex", "key"]]);
  await view.rerender(draw("key"));
  assert.equal(group.querySelectorAll("input:checked").length, 1);
  assert.ok(key.querySelector("input:checked"));
  const password = () => key.querySelector<HTMLInputElement>('input[type="password"]')!;
  await userEvent.fill(password(), "cancel-key");
  await userEvent.click(button(key, t.cancel));
  assert.isNull(password());
  assert.notInclude(key.textContent ?? "", t.agentRecheckAfterConfiguration);
  assert.isEmpty(save.mock.calls);
  await userEvent.click(button(key, t.agentApiKey));
  assert.equal(password().value, "");
  await userEvent.fill(password(), "first-key");
  await userEvent.keyboard("{Enter}");
  assert.deepEqual(save.mock.calls, [["codex", "first-key"]]);
  layers.nextAction = "connect";
  await view.rerender(draw("key", true));
  assert.include(key.textContent ?? "", "••••••••");
  assert.isFalse(button(root, t.agentConnectionActionConnect).disabled);
  await userEvent.click(button(key, t.agentReplaceApiKey));
  await userEvent.fill(password(), "second-key");
  assert.notInclude(key.textContent ?? "", t.agentRecheckAfterConfiguration);
  assert.isTrue(button(root, t.agentConnectionActionConnect).disabled);
  await userEvent.click(button(key, t.save));
  assert.deepEqual(save.mock.calls, [["codex", "first-key"], ["codex", "second-key"]]);
  await userEvent.click(button(key, t.agentRemoveApiKey));
  await userEvent.click(button(group.querySelector(".agent-api-key-removal")!, t.agentRemoveApiKey));
  assert.deepEqual(remove.mock.calls, [["codex"]]);
  await userEvent.click(account.querySelector("input")!);
  assert.deepEqual(change.mock.calls.at(-1), ["codex", "account"]);
  await view.rerender(draw("account"));
  assert.isNull(password());
  assert.equal(root.querySelectorAll("[role=radiogroup]").length, 1);
});

test("CLI 已连接时单独刷新 App，宽窄窗来源等宽、图标名称与检测结果可辨、详情在下方", async () => {
  const layers = agentConnectionLayersFixture({ adapter: "codex", nextAction: "none", runtimeSelection: "codex-cli",
    availability: { state: "available", detail: null, repair: null, options: codex.runtimeOptions.map(option => ({
      ...option, available: true, version: "1.0." + "9".repeat(64), detail: "path/" + "x".repeat(80) })) } });
  const probes: unknown[] = [], switchApp = vi.fn();
  const pending = Promise.withResolvers<void>();
  mockIPC((command, args) => {
    if (command === "check_agent_runtime") { probes.push(args); return pending.promise; }
    if (command === "get_agent_catalog") return { connectionLayers: [layers], definitions: [codex], entries: {} };
    return null;
  });
  await page.viewport(1200, 820);
  const view = await render(panel(layers, { definitions: [codex], onUseCodexApp: switchApp,
    configuration: agentConfigurationFixture({ runtimeSelections: { codex: "codex-cli" } }) }));
  const root = view.container;
  const cli = button(root, "CLI"), app = button(root, "App");
  const refresh = button(root, t.agentRuntimeSourceRefresh("App"));
  const connected = () => {
    assert.equal(cli.getAttribute("aria-pressed"), "true");
    assert.ok(root.querySelector(".agent-connection-table__row--connection .agent-connection-actions__status--ready"));
    assert.isEmpty(switchApp.mock.calls);
  };
  connected();
  try {
    await userEvent.click(refresh);
    assert.deepEqual(probes, [{ adapter: "codex", optionId: "codex-app" }]);
    connected();
  } finally { pending.resolve(); }
  await vi.waitFor(() => assert.isFalse(refresh.disabled));
  connected();
  for (const width of [1200, 420]) {
    await page.viewport(width, 820);
    const left = cli.getBoundingClientRect(), right = app.getBoundingClientRect();
    assert.closeTo(left.width, right.width, 1);
    assert.closeTo(right.top, left.top, 1);
    const scroll = root.querySelector<HTMLElement>(".agent-connection-table-scroll")!;
    assert.equal(scroll.scrollWidth > scroll.clientWidth, width === 420);
    assert.isAtMost(scroll.getBoundingClientRect().right, width);
    for (const item of [cli, app]) {
      const card = item.closest(".agent-runtime-card")!;
      const cardRect = card.getBoundingClientRect();
      const label = item.querySelector("strong")!.getBoundingClientRect();
      const status = card.querySelector<HTMLElement>(".agent-runtime-card__status")!;
      assert.isAtLeast(label.x, cardRect.x - 1);
      assert.isAtMost(label.x + label.width, cardRect.x + cardRect.width + 1);
      assert.isNotEmpty(status.textContent?.trim() ?? "");
      assert.isAtLeast(status.getBoundingClientRect().top, label.bottom - 1);
      assert.ok(item.querySelector("svg"));
    }
    const icon = refresh.getBoundingClientRect();
    assert.isAbove(icon.left, right.left + right.width / 2);
    assert.isAbove(icon.bottom, right.top + right.height / 2);
    const details = root.querySelector<HTMLElement>(".agent-connection-table__value .agent-runtime-details")!;
    assert.ok(details);
    if (!details.hasAttribute("open")) await userEvent.click(details.querySelector("summary")!);
    assert.isAtLeast(details.getBoundingClientRect().top, right.bottom);
    assert.isAtMost(details.getBoundingClientRect().right, scroll.getBoundingClientRect().left + scroll.scrollWidth - scroll.scrollLeft);
  }
  await userEvent.click(app);
  assert.isEmpty(switchApp.mock.calls);
  await userEvent.click(button(document, t.agentSelectionConfirm));
  assert.equal(switchApp.mock.calls.length, 1);
});

const snapshot = import.meta.env.VITE_SDABLE_REVIEW_CURSOR;
if (snapshot !== undefined) {
  test("Host Cursor 快照的原始诊断可从连接行复制", async () => {
    const layers: AgentConnectionLayers = JSON.parse(snapshot);
    assert.equal(layers.adapter, "cursor");
    const warning = layers.connectionWarning;
    assert.ok(warning);
    assert.equal(warning.stage, "protocol");
    const source = warning.diagnostic.data;
    assert.ok(source && typeof source === "object" && "errorId" in source && typeof source.errorId === "string" && source.errorId);
    mockIPC(() => null);
    const view = await render(panel(layers));
    const root = view.container;
    assert.equal(root.querySelectorAll(".agent-tab-warning").length, 1);
    const copy = root.querySelector<HTMLButtonElement>(".agent-connection-table__row--connection .error-copy button")!;
    await userEvent.click(copy);
    await vi.waitFor(async () => {
      const clipboard = vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "";
      const projection = JSON.parse(clipboard);
      assert.equal(projection.errorId, source.errorId);
      const raw = JSON.parse(projection.diagnosticData);
      assert.equal(raw.context.agent, "cursor");
      assert.equal(raw.context.runtime, "cursor-sdk");
      assert.equal(raw.context.agentConnectionStage, "protocol");
      assert.include(clipboard, "controlled SDK refusal");
    });
  });
}

async function verifyCatalogFailure(catalog: AgentMetadataCache, adapter: "opencode" | "malformed") {
  const custom = adapter === "malformed";
  const layers = catalog.connectionLayers?.find(item => item.adapter === adapter);
  assert.ok(layers);
  const warning = layers.connectionWarning;
  assert.ok(warning);
  assert.equal(warning.stage, "protocol");
  const id = sourceErrorId(warning.diagnostic.data);
  assert.ok(id);
  assert.equal(catalog.modelDiscovery?.[adapter]?.state, "failed");
  assert.equal(sourceErrorId(catalog.modelDiscoveryDiagnostics?.[adapter]?.data), id);
  const retries: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "refresh_agent_models") retries.push(args);
    return null;
  });
  const connect = vi.fn();
  const { container: root } = await render(panel(layers, {
    initialAdapter: "opencode",
    configuration: agentConfigurationFixture({ revision: catalog.configurationRevision, customAgents: catalog.customAgents ?? [],
      runtimeSelections: { [adapter]: layers.runtimeSelection }, authenticationSelections: { [adapter]: layers.authenticationSelection } }),
    definitions: catalog.definitions, metadataEntries: catalog.entries, connectionLayers: catalog.connectionLayers ?? [],
    connectionStatesByAdapter: catalog.connectionStates ?? {}, connectionDetailsByAdapter: catalog.connectionDetails ?? {},
    modelDiscovery: catalog.modelDiscovery, modelDiscoveryDiagnostics: catalog.modelDiscoveryDiagnostics,
    onRetryModels: refreshAgentModels, onConnect: connect,
  }));
  const tab = root.querySelector(".agent-brand-icon--" + adapter)!.closest("button")!;
  if (custom) {
    assert.equal(layers.runtimeSelection, "custom-acp");
    assert.include(tab.textContent ?? "", "Malformed");
    const healthy = root.querySelector(".agent-brand-icon--opencode")!.closest("button")!;
    assert.isNull(healthy.querySelector(".agent-tab-warning"));
    assert.isNull(root.querySelector(".error-projection"));
    await userEvent.click(tab);
  }
  assert.ok(tab.querySelector(".agent-tab-warning[role=img]"));
  const row = root.querySelector(".agent-connection-table__row--connection")!;
  assert.equal(root.querySelectorAll(".error-projection").length, 1);
  assert.isNull(root.querySelector(".agent-model-selection__status"));
  assert.include(row.textContent ?? "", id);
  await userEvent.click(row.querySelector<HTMLButtonElement>(".error-copy button")!);
  await vi.waitFor(async () => {
    const clipboard = vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "";
    const projection = JSON.parse(clipboard);
    assert.equal(projection.errorId, id);
    const raw = JSON.parse(projection.diagnosticData);
    assert.equal(raw.context.agent, adapter);
    assert.equal(raw.context.runtime, layers.runtimeSelection);
    assert.equal(raw.context.agentConnectionStage, "protocol");
    assert.equal(raw.context.acp.method, "session/new");
    assert.equal(raw.context.acp.phase, "response");
    assert.equal(raw.context.acp.provider, custom ? "Custom" : "OpenCode");
    assert.isNumber(raw.context.acp.requestId);
    if (custom) assert.equal(raw.context.acp.providerSessionId, "catalog");
    assert.include(clipboard, custom ? "select.options" : "omitted its sessionId");
  });
  await userEvent.click(button(row, t.retry));
  await vi.waitFor(() => assert.deepEqual(retries, [{ adapter }]));
  assert.isEmpty(connect.mock.calls);
}

test("OpenCode 目录 session/new 缺少 sessionId，连接行唯一诊断可复制并重试目录", async () => {
  const detail = "OpenCode ACP catalog session omitted its sessionId";
  const diagnostic = { code: 40501, message: detail, data: { errorId: "opencode-missing-session", technicalDetail: detail,
    context: { agent: "opencode", runtime: "opencode-cli", agentConnectionStage: "protocol",
      acp: { method: "session/new", phase: "response", provider: "OpenCode", requestId: 4 } } } };
  const definition = agentDefinitionFixture({ adapter: "opencode", name: "OpenCode", mode: "conversational",
    runtimeOptions: [{ id: "opencode-cli", label: "CLI", runtimeContract: "opencode-acp" }],
    authenticationOptions: [{ id: "provider", label: "Credentials", credentialKind: "providerCredentials", interaction: "providerConfiguration" }],
    connectionProtocol: { kind: "acp", delivery: "native" } });
  await verifyCatalogFailure({ configurationRevision: "2", definitions: [cursor, definition], entries: {},
    connectionLayers: [agentConnectionLayersFixture({ adapter: "opencode", runtimeSelection: "opencode-cli", authenticationSelection: "provider",
      nextAction: "none", connectionWarning: { stage: "protocol", detail, diagnostic } })],
    modelDiscovery: { opencode: { state: "failed", detail } }, modelDiscoveryDiagnostics: { opencode: diagnostic } }, "opencode");
});

const catalogSnapshot = import.meta.env.VITE_SDABLE_REVIEW_CATALOG;
if (catalogSnapshot !== undefined) {
  test("Host OpenCode 完整目录 session/new 缺少 sessionId 的复制和重试", () => verifyCatalogFailure(JSON.parse(catalogSnapshot), "opencode"));
}

const malformedSnapshot = import.meta.env.VITE_SDABLE_REVIEW_MALFORMED;
if (malformedSnapshot !== undefined) {
  test("Host Malformed 自定义 ACP 畸形模型的复制和重试", () => verifyCatalogFailure(JSON.parse(malformedSnapshot), "malformed"));
}

function KeySettings() {
  const actions = useProjectEntryAgentActions({ desktop: true, settingsOpen: true, t, setChatSurface: () => {} });
  const { agentConfiguration, agentMetadata, agentSettingsError } = useApplicationAgents({ desktop: true, unknownError: t.unknownError });
  const layers = agentMetadata.connectionLayers?.[0];
  if (!layers) return null;
  return panel(layers, { configuration: agentConfiguration, definitions: agentMetadata.definitions, error: agentSettingsError,
    onSaveApiKey: actions.saveApiKey, onRemoveApiKey: actions.removeApiKey });
}

for (const action of ["save", "replace", "remove"]) {
  test.each([true, false])("API Key " + action + " 失败后回读实际存在性 %s，原位复制安全诊断和重试", async present => {
    const codex = agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational",
      runtimeOptions: [{ id: "cli", label: "CLI", runtimeContract: "codex-app-server-acp" }],
      authenticationOptions: [{ id: "account", label: "Account", credentialKind: "account", interaction: "login" },
        { id: "key", label: "API Key", credentialKind: "apiKey", interaction: "secretEditor" }] });
    const config = agentConfigurationFixture({ revision: "1", runtimeSelections: { codex: "cli" }, authenticationSelections: { codex: "key" } });
    const secret = "private-key-for-test";
    const id = "store-" + action + "-" + present;
    const reports: string[] = [];
    const stop = errorReporter.subscribe(({ error, id: reportId }) => {
      if (error instanceof AppResponseError && error.diagnostic.errorId === id) reports.push(reportId);
    });
    onTestFinished(() => {
      stop();
      for (const reportId of reports) errorReporter.dismiss(reportId);
    });
    const writes: string[] = [];
    let stored = action !== "save";
    let reads = 0;
    mockIPC((command, args) => {
      if (command === "list_projects") return [];
      if (command === "get_agent_configuration") return config;
      if (command === "get_agent_catalog") {
        reads++;
        const state = stored ? "ready" : "missing";
        const layers = agentConnectionLayersFixture({ adapter: "codex", runtimeSelection: "cli", authenticationSelection: "key",
          nextAction: stored ? "connect" : "authenticate", connection: { state: "disconnected", version: null, detail: null },
          authentication: { state, methods: [], detail: null, options: [
            { authenticationId: "account", state: "ready", account: "other-account", detail: "other-account" },
            { authenticationId: "key", state, account: null, detail: null }] } });
        return { configurationRevision: "1", definitions: [codex], entries: {}, connectionLayers: [layers] };
      }
      if (command === "discover_agent_connection_sources") return null;
      writes.push(command);
      const remove = command === "remove_agent_api_key";
      assert.deepEqual(args, remove ? { adapter: "codex" } : { adapter: "codex", apiKey: secret });
      if (writes.length === 1) {
        stored = present;
        throw { code: 40501, message: "credential store failed", data: { errorId: id, technicalDetail: "safe storage fault" } };
      }
      stored = !remove;
      return config;
    }, { shouldMockEvents: true });
    const { container: root } = await render(<KeySettings />);
    await vi.waitFor(() => assert.include(root.textContent ?? "", "other-account"));
    const key = root.querySelector(".agent-auth-option[data-selected=true]")!;
    const input = () => key.querySelector<HTMLInputElement>('input[type="password"]');
    const submit = async (remove: boolean) => {
      if (remove) {
        await userEvent.click(button(key, t.agentRemoveApiKey));
        await userEvent.click(button(root.querySelector(".agent-api-key-removal")!, t.agentRemoveApiKey));
      } else {
        if (!input()) await userEvent.click(button(key, t.agentReplaceApiKey));
        await userEvent.fill(input()!, secret);
        await userEvent.click(button(key, t.save));
      }
    };
    const before = reads;
    await submit(action === "remove");
    await vi.waitFor(() => {
      assert.isAbove(reads, before);
      assert.include(key.textContent ?? "", id);
    });
    assert.equal(root.querySelectorAll(".error-projection").length, 1);
    assert.lengthOf(reports, 1);
    assert.isNull(root.querySelector(".agent-api-key-removal"));
    assert.equal(key.textContent?.includes("••••••••"), present);
    assert.equal(input()?.value, present ? undefined : "");
    assert.include(root.textContent ?? "", "other-account");
    await userEvent.click(key.querySelector<HTMLElement>(".error-projection__details > summary")!);
    assert.ok(key.querySelector(".error-projection__details[open]"));
    assert.notInclude(root.innerHTML, secret);
    await userEvent.click(key.querySelector<HTMLButtonElement>(".error-copy button")!);
    await vi.waitFor(async () => {
      const clipboard = vi.mocked(navigator.clipboard.writeText).mock.lastCall?.[0] ?? "";
      assert.equal(JSON.parse(clipboard).errorId, id);
      assert.include(clipboard, "safe storage fault");
      assert.notInclude(clipboard, secret);
    });
    const retryRemove = action === "remove" && present;
    await submit(retryRemove);
    await vi.waitFor(() => {
      assert.isNull(root.querySelector(".error-projection"));
      assert.equal(key.textContent?.includes("••••••••"), !retryRemove);
    });
    assert.deepEqual(writes, [action === "remove" ? "remove_agent_api_key" : "save_agent_api_key", retryRemove ? "remove_agent_api_key" : "save_agent_api_key"]);
  });
}

test("修复入口定位到 Host 的启动程序，过期目录不能表示当前来源", async () => {
  mockIPC(() => null);
  const layers = agentConnectionLayersFixture({
    adapter: "cursor", runtimeSelection: "cursor-sdk",
    launchSource: { program: "/opt/SDK/runtime", modelsOnDemand: true },
  });
  const back = vi.fn();
  const props = { initialAdapter: "codex", repair: { adapter: "cursor" }, onReturnToIntent: back };
  const view = await render(panel(layers, props));
  const source = view.container.querySelector(".agent-launch-source");
  assert.include(source?.textContent ?? "", "/opt/SDK/runtime");
  assert.include(source?.textContent ?? "", t.agentModelOnDemand);
  await userEvent.click(button(view.container, t.agentReturnToIntent));
  assert.equal(back.mock.calls.length, 1);
  await view.rerender(panel(layers, { ...props, observationHistorical: true }));
  assert.isNull(view.container.querySelector(".agent-launch-source"));
});

test("已验证且空闲时可按需连接，不能把历史目录当成当前可用", async () => {
  mockIPC(() => null);
  const layers = agentConnectionLayersFixture({
    adapter: "cursor", nextAction: "connect", runtimeSelection: "cursor-sdk",
    availability: { state: "available", repair: null, detail: null, options: [{ id: "cursor-sdk", label: "SDK", version: "1", available: true, detail: null }] },
    connection: { state: "disconnected", detail: null, version: null },
  });
  const props = { conversationAvailable: { cursor: true } };
  const view = await render(panel(layers, props));
  assert.include(view.container.textContent ?? "", t.agentConnectionOnDemand);
  await view.rerender(panel(layers, { ...props, observationHistorical: true }));
  assert.notInclude(view.container.textContent ?? "", t.agentConnectionOnDemand);
  await view.rerender(panel(layers, { conversationAvailable: { cursor: false } }));
  assert.notInclude(view.container.textContent ?? "", t.agentConnectionOnDemand);
});
