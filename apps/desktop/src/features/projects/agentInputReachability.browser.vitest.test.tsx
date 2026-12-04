import { assert } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { userEvent } from "vitest/browser";
import { createElement, type ComponentProps } from "react";
import { afterEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { selectableAgents } from "../../components/agent/agentCatalog";
import { AssistantComposer } from "../chat/AssistantComposer";
import { AssistantThread } from "../chat/AssistantThread";
import { ProjectEntryChatContent } from "./ProjectEntryChatContent";
import { useAgentSessionRuntime } from "./useAgentSessionRuntime";
import { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import { useProjectEntrySessionActions } from "./useProjectEntrySessionActions";
import { applicationStore } from "../../state/application/applicationStore";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { selectAgentModels } from "../settings/useApplicationAgents";
import { locales } from "../../i18n/locales";
import type { AgentMetadataCache } from "../../types/session";
import type { Project } from "../../types/project";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { agentConnectionLayersFixture, agentDefinitionFixture, agentMetadataEntryFixture, agentModelFixture, agentProbeFixture } from "../../../../../quality/fixtures/data/domain-data";

const boundary = vi.hoisted(() => ({ thread: null as ComponentProps<typeof AssistantThread> | null }));
vi.mock("../chat/AssistantThread", () => ({ AssistantThread: (props: ComponentProps<typeof AssistantThread>) => { boundary.thread = props; return null; } }));
vi.mock("@assistant-ui/react", async original => {
  const { createElement } = await import("react");
  return { ...await original<typeof import("@assistant-ui/react")>(),
    useAui: () => ({ composer: { send: () => assert.fail("目录失败不能发送") } }),
    useAuiState: (selector: (state: { composer: { canSend: boolean; attachments: unknown[] } }) => unknown) => selector({ composer: { canSend: true, attachments: [] } }),
    ComposerPrimitive: { Attachments: () => null, Input: ({ submitMode: _submitMode, ...props }: Record<string, unknown>) => createElement("textarea", props) },
  };
});
afterEach(async () => { await cleanup(); clearMocks(); });
const t = locales["zh-CN"];
function catalog(connection: "disconnected" | "failed"): AgentMetadataCache {
  const probeA = agentProbeFixture({ id: "codex" });
  const probeB = agentProbeFixture({ id: "claude" });
  return { configurationRevision: "config", definitions: [probeA, probeB].map(probe => agentDefinitionFixture({ adapter: probe.id, name: probe.name, mode: "conversational" })),
    entries: { codex: agentMetadataEntryFixture({ adapter: "codex", probe: probeA, models: [agentModelFixture({ id: "a", name: "A" })] }),
      claude: agentMetadataEntryFixture({ adapter: "claude", probe: probeB, models: [] }) },
    initializationStates: { codex: "ready", claude: "failed" }, conversationAvailable: { codex: true, claude: false },
    permissionModes: { codex: ["requestApproval"], claude: ["requestApproval"] },
    modelDiscovery: { codex: { state: "ready", detail: null }, claude: { state: "failed", detail: "Provider catalog request failed" } },
    connectionLayers: [agentConnectionLayersFixture({ adapter: "codex", nextAction: "none" }),
      agentConnectionLayersFixture({ adapter: "claude", nextAction: "connect", connection: { state: connection, detail: null, version: null }, capability: { state: "ready", detail: null, version: null } })],
  };
}
async function harness(metadata: AgentMetadataCache, draftOverride?: import("./useAgentSessionRuntime").ChatDraft) {
  const workspace = createWorkspaceStore();
  const project = createProjectStore("project");
  workspace.selectChat("project", { kind: "draft", draft: draftOverride ?? { instanceId: "draft", sessionSpace: "changes", subject: null, trigger: "changesNewSession", adapter: "codex", model: "a" } });
  const setChatSurface = Object.assign((value: Parameters<typeof workspace.selectChat>[1]) => workspace.selectChat("project", value), { current: () => workspace.read("project").chatSurface });
  const pending = () => { const surface = setChatSurface.current(); assert.equal(surface.kind, "draft"); return surface.kind === "draft" ? surface.draft : assert.fail(); };
  localStorage.setItem("sdable.locale", "zh-CN");
  applicationStore.setState(data => ({ agentCatalog: metadata, agentFeedback: { ...data.agentFeedback, operations: {}, connectorChecks: {} } }));
  const retries: string[] = [], sends: string[] = [], settings: string[] = [], draftTransports: Record<string, unknown>[] = [];
  mockIPC((command, args) => {
    if (command === "refresh_agent_models") { retries.push(String((args as Record<string, unknown>).adapter)); return null; }
    if (command === "get_agent_catalog") return metadata;
    if (command === "prepare_changes_draft_transport") {
      const request = (args as Record<string, unknown>);
      draftTransports.push(request);
      return request.enabled === true ? "session:prepared-draft" : null;
    }
    if (["ensure_agent_models", "load_agent_intent_model_parameters"].includes(command)) { sends.push(command); return null; }
    if (command === "load_agent_draft_model_parameters") { sends.push(command); return "session:prepared-draft"; }
    sends.push(command);
    throw new Error(`Unexpected ${command}`);
  });
  let agentActions!: ReturnType<typeof useProjectEntryAgentActions>;
  let activeRuntime!: ReturnType<typeof useAgentSessionRuntime>;
  let activeSessionActions!: ReturnType<typeof useProjectEntrySessionActions>;
  const readRuntime = () => useAgentSessionRuntime({ projectScope: project, desktop: false, locale: "zh-CN", errorCopy: { current: "error" }, agentSessions: [],
    evidenceReviewBySessionId: {}, selectedChange: null, behaviorPanel: null, selectedChatSessionId: null, selectedChatSessionIdRef: { current: null },
    pendingSessionRequest: pending(), projectedActiveSessionIds: [], activeDraftSessionIdRef: { current: null }, agentConfiguration: null,
    intentProjection: null, agentMetadata: metadata, agentModels: selectAgentModels(metadata) });
  function model() {
    return projectEntryModelFixture({ ...activeRuntime, projectScope: project, selectedProject: { id: "project", available: true } as Project,
      pendingSessionRequest: pending(), selectedProjectIdRef: { current: "project" }, setChatSurface, agentMetadata: metadata, agentModels: selectAgentModels(metadata) });
  }
  const readSessionActions = () => useProjectEntrySessionActions({ ...model(), ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => "requestApproval" });
  const inputContainer = document.body.appendChild(document.createElement("div"));
  function Consumer() {
    agentActions = useProjectEntryAgentActions({ desktop: false, settingsOpen: false, t, setChatSurface });
    activeRuntime = readRuntime();
    activeSessionActions = readSessionActions();
    return createElement(ProjectEntryChatContent, { conversation: model(), commands: { ...agentActions, ...activeSessionActions },
      definitionRecovery: { feedback: null, resume: async () => {} }, agentPermissionMode: "requestApproval", setPreferredAgentPermissionMode() {},
      sessionHasActiveWork: () => false, openAgentSettings(adapter) { if (adapter) settings.push(adapter); }, openDetailSection() {}, publishAction() {} });
  }
  const view = await render(createElement(Consumer));
  const thread = async () => { await view.rerender(createElement(Consumer)); return boundary.thread!; };
  const runtime = async () => { await thread(); return activeRuntime; };
  const sessionActions = async () => { await thread(); return activeSessionActions; };
  async function composer(props: ComponentProps<typeof AssistantThread>) {
    const draft = workspace.read("project").composerDrafts[props.composerKey] ?? "";
    await render(createElement(AssistantComposer, { ...props, inputLabel: "输入消息", agent: props.agent, disabled: !props.onSend, draftText: draft,
      agentBound: props.agentBound ?? false, model: props.model ?? "", modelLabel: props.modelLabel ?? "",
      models: props.models, reasoningEffort: props.reasoningEffort ?? "", attachmentsEnabled: false, onSelectionChange() {},
      onDraftTextChange: value => workspace.editComposerDrafts("project", current => ({ ...current, [props.composerKey]: value })),
      sending: false }), { container: inputContainer });
    return inputContainer;
  }
  return { agentActions, pending, runtime, thread, composer, sessionActions, retries, sends, settings, draftTransports, workspace };
}

for (const connection of ["disconnected", "failed"] as const) {
  test(`已验证B目录失败且${connection}时，从A切换B可编辑并进入设置恢复，发送仍拒绝`, async () => {
    const metadata = catalog(connection);
    const h = await harness(metadata);
    assert.deepEqual(selectableAgents(metadata).map(option => option.id), ["codex", "claude"]);
    const initial = await h.thread();
    assert.deepEqual(initial.agents.map(option => option.id), ["codex", "claude"]);
    initial.onAgentChange("claude");
    assert.equal(h.pending().adapter, "claude", "生产切换回调必须允许进入B输入区");
    assert.equal(metadata.connectionLayers![1]!.connection.state, connection);
    assert.equal((await h.runtime()).activeAdapterId, "claude");
    assert.deepEqual((await h.runtime()).chatAgentOptions, initial.agents, "已选B和从A新选B消费同一可达性投影");
    let props = await h.thread();
    assert.equal(props.initializationState, "failed");
    assert.equal(props.modelDiscovery?.detail, null, "具体目录故障留在 Settings，Composer 只投影局部状态");
    assert.equal(props.onSend, undefined);
    const composer = await h.composer(props);
    const input = composer.querySelector("textarea")!;
    assert.equal(input.disabled, false);
    await userEvent.fill(input, "B的未发送草稿");
    props = await h.thread();
    assert.equal(h.workspace.read("project").composerDrafts[props.composerKey], "B的未发送草稿");
    const updated = await h.composer(props);
    const button = updated.querySelector<HTMLButtonElement>('button[type="submit"]')!;
    assert.equal(button.disabled, true);
    const retry = Array.from(updated.querySelectorAll("button")).find(button => button.textContent?.trim() === t.settings);
    assert.ok(retry);
    assert.equal(h.retries.length, 0, "切换不得自动重试或重放消息");
    await userEvent.click(retry);
    assert.deepEqual(h.settings, ["claude"], "当前目录失败从 Composer 导向对应 Agent 设置");
    assert.deepEqual(h.retries, [], "输入区不自动或直接重试失败目录");
    const result = await (await h.sessionActions()).submitPendingAgentMessage("B的未发送草稿", [], { model: "saved-b", reasoningEffort: null, serviceTier: null }, h.pending());
    assert.equal(result.kind, "admission-failed");
    assert.deepEqual(h.sends, []);
    assert.equal(h.workspace.read("project").composerDrafts[(await h.thread()).composerKey], "B的未发送草稿");
  });
}

test("未验证或缺少会话能力的B不会出现在新选择，也不能经切换回调绕过", async () => {
  const metadata = catalog("disconnected");
  const h = await harness(metadata);
  for (const patch of [{ state: "detected" as const, chatCapable: true }, { state: "ready" as const, chatCapable: false }]) {
    Object.assign(metadata.entries.claude!.probe, patch);
    assert.deepEqual(selectableAgents(metadata).map(option => option.id), ["codex"]);
    h.agentActions.changePendingSessionAgent("claude");
    assert.equal(h.pending().adapter, "codex");
  }
  assert.deepEqual(h.retries, []);
  assert.deepEqual(h.sends, []);
});

function cursorOnDemandCatalog(): AgentMetadataCache {
  const probe = agentProbeFixture({ id: "cursor", name: "Cursor" });
  const codex = agentProbeFixture({ id: "codex", name: "Codex" });
  return { configurationRevision: "cursor-config",
    definitions: [agentDefinitionFixture({ adapter: "cursor", name: "Cursor", mode: "conversational", modelDiscovery: "onDemand" }),
      agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational" })],
    entries: { cursor: agentMetadataEntryFixture({ adapter: "cursor", probe, models: [agentModelFixture({ id: "deepseek-v41-flash-1017", name: "DeepSeek" })] }),
      codex: agentMetadataEntryFixture({ adapter: "codex", probe: codex, models: [agentModelFixture({ id: "codex-model", name: "Codex model" })] }) },
    initializationStates: { cursor: "ready", codex: "ready" }, conversationAvailable: { cursor: true, codex: true },
    permissionModes: { cursor: ["requestApproval", "approveForMe"], codex: ["requestApproval"] },
    modelDiscovery: { cursor: { state: "pending", detail: null }, codex: { state: "ready", detail: null } },
    connectionLayers: [agentConnectionLayersFixture({ adapter: "cursor", nextAction: "none" }), agentConnectionLayersFixture({ adapter: "codex", nextAction: "none" })] };
}

test("非保留草稿选 Cursor 模型时读取临时档位，不准备 Changes 草稿会话", async () => {
  const metadata = cursorOnDemandCatalog();
  const h = await harness(metadata, { instanceId: "specs-draft", sessionSpace: "specs", subject: null, trigger: "specsNewSession", adapter: "cursor", model: "deepseek-v41-flash-1017" });
  const props = await h.thread();
  props.onModelChoose!("deepseek-v41-flash-1017");
  await vi.waitFor(() => assert.ok(h.sends.includes("load_agent_intent_model_parameters")));
  assert.ok(!h.sends.includes("load_agent_draft_model_parameters"));
});

test("changeNewSession 草稿选 Cursor 模型时准备草稿会话，放弃草稿时释放同一 reservation", async () => {
  const metadata = cursorOnDemandCatalog();
  const h = await harness(metadata, { instanceId: "change-draft", sessionSpace: "changes", subject: { kind: "change", changeId: "change-1" }, trigger: "changeNewSession", adapter: "cursor", model: "deepseek-v41-flash-1017" });
  const props = await h.thread();
  props.onModelChoose!("deepseek-v41-flash-1017");
  await vi.waitFor(() => assert.ok(h.sends.includes("load_agent_draft_model_parameters")));
  assert.ok(!h.sends.includes("load_agent_intent_model_parameters"));
  h.agentActions.changePendingSessionAgent("codex");
  assert.equal(h.pending().adapter, "codex");
  await h.thread();
  await vi.waitFor(() => assert.ok(h.draftTransports.some(call => call.enabled === false && call.reservation === "session:prepared-draft")), { timeout: 3000 });
});

test("changesNewSession 草稿选 Cursor 模型时准备可被首发接管的草稿会话", async () => {
  const metadata = cursorOnDemandCatalog();
  const h = await harness(metadata, { instanceId: "general-draft", sessionSpace: "changes", subject: null, trigger: "changesNewSession", adapter: "cursor", model: "deepseek-v41-flash-1017" });
  const props = await h.thread();
  props.onModelChoose!("deepseek-v41-flash-1017");
  await vi.waitFor(() => assert.ok(h.sends.includes("load_agent_draft_model_parameters")));
  assert.ok(!h.sends.includes("load_agent_intent_model_parameters"));
});
