import { assert } from "vitest";
import { cleanup, render, renderHook } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { createElement, type ComponentProps } from "react";
import { afterEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { AgentConnectionsPanel } from "./AgentConnectionsPanel";
import { AgentConnectionNotice } from "../chat/AgentConnectionNotice";
import { agentModelAdmission } from "../../components/agent/agentSendAdmission";
import { agentConnectionUsable, connectionStateLabel, useAgentConnectionAction, useAgentConnectionMaintenance } from "../../components/agent/agentConnection";
import { applicationStore } from "../../state/application/applicationStore";
import { locales } from "../../i18n/locales";
import type { AgentConnectionLayers } from "../../types/session";
import { agentConfigurationFixture, agentConnectionLayersFixture, agentConnectorUpdateFixture, agentDefinitionFixture } from "../../../../../quality/fixtures/data/domain-data";

afterEach(async () => { await cleanup(); clearMocks(); });


function button(container: HTMLElement, name: string) {
  const result = Array.from(container.querySelectorAll("button")).find(button => button.textContent?.trim() === name || button.getAttribute("aria-label") === name);
  assert.ok(result, "Missing action: " + name); return result;
}
const t = locales["zh-CN"];
const definition = agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational",
  runtimeOptions: [{ id: "system", label: "CLI", runtimeContract: "acp" }], connectionProtocol: { kind: "acp", delivery: "managed" } });
function readyLayers() {
  return agentConnectionLayersFixture({ adapter: "codex", nextAction: "install",
    install: { state: "missing", detail: null, version: null },
    maintenance: { action: "refreshUpdate", detail: null },
    availability: { state: "available", detail: null, repair: null,
      options: [{ id: "system", label: "CLI", available: true, version: "1", detail: null }] },
    connectorUpdate: agentConnectorUpdateFixture({ adapter: "codex", state: "checked", candidate: {
      definition: { adapter: "codex", package: "connector", version: "1.0.0", entry: "index.js", integrity: "fixture", releaseNotes: "Fixture candidate", upstreamVersion: null, verifiedAgainst: null },
      directory: { package: "connector", version: "1.0.0", integrity: "fixture", archiveUrl: "https://example.test/connector.tgz", catalogSha256: "fixture" },
      basis: { nodeDigest: "old-node", selectedClient: { executablePath: "/fixture/agent", version: "1" } }, confirmationToken: "retained-candidate",
    } }),
  });
}
function renderPanel(layers: AgentConnectionLayers, onConnect: (adapter: string) => void = () => {}) {
  return createElement(AgentConnectionsPanel, { probes: [], configuration: agentConfigurationFixture({ runtimeSelections: { codex: "system" } }), error: null,
    definitions: [definition], modelsByAdapter: {}, metadataEntries: {}, connectionStatesByAdapter: {}, connectionDetailsByAdapter: {}, connectionLayers: [layers], t,
    onConnect, onRunLogin: async () => null, onOpenAuthConfiguration() {}, onSaveApiKey: async () => true,
    onRemoveApiKey: async () => true, onAuthenticationChange() {}, onUseSystem() {}, onUseCodexApp() {}, onPreferredAgentsChange() {},
  } satisfies ComponentProps<typeof AgentConnectionsPanel>);
}
function installButton(container: HTMLElement) {
  const group = container.querySelector<HTMLElement>('[role="group"][aria-label="' + t.agentStepInstall + '"]');
  assert.ok(group, "候选安装材料仍可见");
  return group.querySelector<HTMLButtonElement>("button")!;
}
function harness(layers: AgentConnectionLayers) {
  localStorage.setItem("sdable.locale", "zh-CN");
  applicationStore.setState(data => ({ agentFeedback: { ...data.agentFeedback, operations: {}, connectorChecks: {} } }));
  const installs: unknown[] = [];
  const probes: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "install_agent_connector") { installs.push(args); return { adapter: "codex", state: "ready", version: "1.0.0", detail: null, supportSource: null }; }
    if (command === "get_agent_connector_updates") return [layers.connectorUpdate];
    if (command === "check_agent_connector_updates") { probes.push(args); return [layers.connectorUpdate]; }
    if (command === "get_agent_catalog") return { ...applicationStore.getState().agentCatalog, connectionLayers: [layers] };
    throw new Error(`Unexpected ${command}`);
  });
  return { installs, probes };
}
const unavailable: [string, (layers: AgentConnectionLayers) => void][] = [
  ["全部Runtime缺失", layers => {
    layers.nextAction = "download";
    layers.availability = { state: "missing", detail: "all runtimes missing", repair: null, options: [{ id: "system", label: "CLI", available: false, version: null, detail: "not found" }] };
  }],
  ["Node未配置", layers => {
    layers.nextAction = "node";
    layers.node = { state: "missing", version: null, detail: "Node executable is not configured" };
  }],

];
test("配置资格撤销后Host的Connect投影在生产Panel中可执行，连接失败后仍可重试", async () => {
  for (const state of ["disconnected", "failed"] as const) {
    const layers = readyLayers();
    layers.install = { state: "ready", version: "1", detail: null };
    layers.capability = { state: "unknown", version: null, detail: "Current configuration requires protocol verification" };
    layers.connection = { state, version: null, detail: state === "failed" ? "initialize failed" : null };
    layers.nextAction = "connect"; harness(layers);
    const connected: string[] = [], view = await render(renderPanel(layers, adapter => connected.push(adapter)));
    const connect = button(view.container, state === "failed" ? t.retry : t.agentConnectionActionConnect);
    assert.equal(connect.disabled, false); await userEvent.click(connect);
    assert.deepEqual(connected, ["codex"]); await view.unmount();
  }
});
for (const [name, invalidate] of unavailable) {
  test("保留候选后" + name + "，Panel与Hook拒绝安装；机器恢复后可显式安装", async () => {
    const layers = readyLayers(), { installs, probes } = harness(layers), panel = await render(renderPanel(layers));
    const originalCandidate = layers.connectorUpdate!.candidate;
    assert.equal(installButton(panel.container).disabled, false);
    invalidate(layers); await panel.rerender(renderPanel(layers));
    const install = installButton(panel.container), probe = button(panel.container, t.agentConnectionActionRefreshUpdateConnector);
    assert.equal(install.disabled, true); assert.equal(probe.disabled, true);
    install.click(); probe.click();
    const hook = await renderHook(() => {
      const action = useAgentConnectionAction({ adapter: "codex", layers, t, onConnect() {}, onRunLogin: async () => {} });
      const maintenance = useAgentConnectionMaintenance({ adapter: "codex", layers, t, onProbeCandidate: action.probeCandidate });
      return { action, maintenance };
    });
    await hook.result.current.action.installCandidate(); await hook.result.current.action.probeCandidate(); await hook.result.current.maintenance.run();
    assert.deepEqual(installs, []); assert.deepEqual(probes, []); assert.equal(hook.result.current.maintenance.label, null);
    assert.equal(layers.connectorUpdate!.candidate, originalCandidate);
    await hook.unmount();
    const restored = readyLayers(); layers.node = restored.node; layers.availability = restored.availability; layers.nextAction = "install";
    await panel.rerender(renderPanel(layers)); assert.equal(installButton(panel.container).disabled, false);
    await userEvent.click(installButton(panel.container)); await vi.waitUntil(() => installs.length === 1);
    assert.deepEqual(installs, [{ adapter: "codex", confirmationToken: "retained-candidate" }]);
  });
}

test("存活连接的明确认证需求优先，使用位置提供配置和重查", async () => {
  const layers = readyLayers(); layers.nextAction = "authenticate";
  layers.install = { state: "ready", version: "1", detail: null };
  layers.connection = { state: "connected", version: null, detail: null };
  layers.capability = { state: "ready", version: null, detail: null }; harness(layers);
  assert.equal(agentConnectionUsable(layers), false); assert.equal(connectionStateLabel(layers, t), t.agentConnectionStateNeedsLogin);
  const configure = vi.fn(), recheck = vi.fn(), login = vi.fn(async () => {}), view = await render(createElement(AgentConnectionNotice, { adapter: "codex", agentName: "Codex", layers, t, onConnect() {}, onRunLogin: login, onAuthenticate: configure, onRecheck: recheck }));
  assert.equal(view.container.querySelector('button[aria-label="复制报错信息"]'), null);
  await userEvent.click(button(view.container, t.agentOpenConfiguration));
  await userEvent.click(button(view.container, t.agentRefreshAuthentication));
  assert.deepEqual(configure.mock.calls, [["codex"]]); assert.deepEqual(recheck.mock.calls, [["codex"]]); assert.equal(login.mock.calls.length, 0);
  layers.nextAction = "none"; assert.equal(agentConnectionUsable(layers), true);
});

test("设置连接动作按声明的认证方式路由账号登录与 Provider 配置", async () => {
  for (const [adapter, interaction, credentialKind] of [["codex", "login", "account"], ["claude", "login", "account"], ["cursor", "login", "account"], ["opencode", "providerConfiguration", "providerCredentials"]] as const) {
    const layers = readyLayers(); layers.adapter = adapter; layers.nextAction = "authenticate";
    layers.install = { state: "ready", version: "1", detail: null }; harness(layers);
    const login = vi.fn(async () => null), configure = vi.fn(), view = await render(createElement(AgentConnectionsPanel, { ...renderPanel(layers).props, initialAdapter: adapter,
      definitions: [agentDefinitionFixture({ adapter, name: adapter, mode: "conversational", authenticationOptions: [{ id: "auth", label: "Auth", credentialKind, interaction }] })],
      onRunLogin: login, onOpenAuthConfiguration: configure }));
    await userEvent.click(button(view.container, interaction === "login" ? t.agentConnectionActionLogin : t.agentOpenConfiguration));
    assert.equal(login.mock.calls.length, interaction === "login" ? 1 : 0);
    assert.equal(configure.mock.calls.length, interaction === "providerConfiguration" ? 1 : 0); await view.unmount();
  }
});

test("Provider 与 API key 配置后可显式准备，目录完成前仍不可发送", async () => {
  for (const [adapter, interaction, credentialKind] of [["opencode", "providerConfiguration", "providerCredentials"], ["custom-acp", "providerConfiguration", "providerCredentials"], ["codex", "secretEditor", "apiKey"]] as const) {
    const layers = readyLayers(); layers.adapter = adapter; layers.nextAction = "authenticate";
    layers.install = { state: "ready", version: "1", detail: null };
    layers.authentication = { ...layers.authentication, state: "missing", options: [{ authenticationId: "auth", state: "unchecked", account: null, detail: null }] }; harness(layers);
    const login = vi.fn(async () => null), configure = vi.fn(), connect = vi.fn(), view = await render(createElement(AgentConnectionsPanel, { ...renderPanel(layers).props, initialAdapter: adapter,
      definitions: [{ ...agentDefinitionFixture({ adapter: "codex", name: adapter, mode: "conversational", authenticationOptions: [{ id: "auth", label: "Auth", credentialKind, interaction }] }), adapter }],
      onConnect: connect, onRunLogin: login, onOpenAuthConfiguration: configure }));
    if (interaction === "providerConfiguration") {
      await userEvent.click(button(view.container, t.agentOpenConfiguration));
      assert.deepEqual(configure.mock.calls, [[adapter]]);
    }
    assert.equal(login.mock.calls.length, 0);
    if (interaction === "secretEditor") {
      const editor = view.container.querySelector<HTMLInputElement>('input[type="password"]');
      assert.ok(editor, "API key 采用实际内联凭据编辑器");
      await userEvent.fill(editor, "fixture-secret");
      assert.equal(editor.value, "fixture-secret");
    }
    assert.equal(connect.mock.calls.length, 0);
    const recheck = button(view.container, t.agentRecheckAfterConfiguration); assert.equal(recheck.disabled, false);
    await userEvent.click(recheck); assert.deepEqual(connect.mock.calls, [[adapter]]);
    assert.equal(agentModelAdmission("authenticationRequired", { state: "authenticationRequired", detail: null }), false);
    assert.equal(agentModelAdmission("ready", { state: "loading", detail: null }), false);
    assert.equal(agentModelAdmission("ready", { state: "ready", detail: null }), true); await view.unmount();
  }
});

test("来源准备区按来源结算缺失与待检测，不提供认证或连接动作", async () => {
  const layers = agentConnectionLayersFixture({ adapter: "codex", nextAction: "download",
    install: { state: "missing", detail: null, version: null },
    availability: { state: "missing", detail: null, repair: null,
      options: [{ id: "codex-cli", label: "CLI", available: false, checked: true, version: null, detail: "not found through the login shell" }] } });
  harness(layers);
  const view = await render(createElement(AgentConnectionsPanel, { probes: [], configuration: agentConfigurationFixture(), error: null,
    definitions: [agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational",
      runtimeOptions: [{ id: "codex-cli", label: "CLI", runtimeContract: "acp" }, { id: "codex-app", label: "App", runtimeContract: "acp" }],
      connectionProtocol: { kind: "acp", delivery: "managed" } })],
    modelsByAdapter: {}, metadataEntries: {}, connectionStatesByAdapter: {}, connectionDetailsByAdapter: {}, connectionLayers: [layers], t,
    onConnect() {}, onRunLogin: async () => null, onOpenAuthConfiguration() {}, onSaveApiKey: async () => true,
    onRemoveApiKey: async () => true, onAuthenticationChange() {}, onUseSystem() {}, onUseCodexApp() {}, onPreferredAgentsChange() {},
  } satisfies ComponentProps<typeof AgentConnectionsPanel>));
  const summary = view.container.querySelector<HTMLElement>(".agent-connection-summary")!;
  assert.ok(summary, "来源准备区仍可见");
  assert.match(summary.textContent ?? "", new RegExp(t.agentRuntimeSourceNotDetected("CLI")));
  assert.match(summary.textContent ?? "", new RegExp(t.agentRuntimeSourcePending));
  const labels = Array.from(view.container.querySelectorAll("button")).map(element => element.textContent?.trim() ?? element.getAttribute("aria-label"));
  assert.equal(labels.includes(t.agentConnectionActionLogin), false);
  assert.equal(labels.includes(t.agentConnectionActionConnect), false);
  assert.ok(button(view.container, t.agentRuntimeSourceRefresh("CLI")), "缺失来源保留单项复测入口");
  assert.ok(button(view.container, t.agentRuntimeSourceRefresh("App")), "待检测来源保留检测入口");
  await view.unmount();
});
