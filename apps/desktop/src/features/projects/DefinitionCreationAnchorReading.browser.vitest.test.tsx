import { planRecord } from "../chat/definitionPlanTestFixtures";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { projectEntryModelFixture } from "../../../../../quality/cases/application/fixtures/project-entry-model";
import { projectEntryAgentActionsFixture, projectEntrySessionActionsFixture } from "../../../../../quality/cases/application/fixtures/project-entry-actions";
import { actionExecutionFixture, agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { ipcArguments } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { ProjectEntryChatContent } from "./ProjectEntryChatContent";
import type { DefinitionReview } from "../../lib/definitionReview";
import type { DefinitionSaveCommand, DefinitionSaveResult } from "../../types/session";
import "../../styles/app.scss";

let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();

  container = undefined;
  clearMocks();
});

test("完整方案创建结果从会话方案入口读取，重新打开仍关联原保存命令和 Change", async () => {
  const projectId = `definition-creation:${crypto.randomUUID()}`;
  const session = agentSessionFixture({ id: "definition-create-session", projectId, adapter: "claude", status: "connected", trigger: "changesNewSession", subject: null });
  const proposalEventId = "plan-version:original";
  const changeId = "change:original";
  const review: DefinitionReview = { version: 1, locale: "zh-CN", title: "完整方案创建结果", description: "原方案的精确介绍。",
    documents: { proposal: "原 Proposal 正文。", design: "原 Design 正文。", tasks: "原 Tasks 正文。", specs: [{ capability: "example", content: "原 Spec 正文。" }] } };
  const save: DefinitionSaveCommand = { commandId: "save:original", eventId: "definition-save:save:original",     proposal: { eventId: proposalEventId, review, fingerprint: "review:original", materialCommit: "fixture-head" },
    basis: { changeRevision: 0, workspaceHead: "fixture-head" }, actionExecutionId: "definition-save:save:original", changeId, lastError: null };
  const action = actionExecutionFixture({ id: save.actionExecutionId, projectId, sessionId: session.id, changeId, kind: "defineChange", status: "completed" });
  const result: DefinitionSaveResult = { command: save, action,
    result: { status: "completed", actionExecutionId: action.id, changeRevision: 1, definitionFingerprint: "definition:original", requirements: [], valid: true },
    createdChange: { id: changeId, projectId, title: review.title!, description: review.description, stage: "Draft" }, error: null, ownerActive: false };
  const calls: string[] = [];
  mockIPC((command, payload) => {
    calls.push(command);
    const args = ipcArguments(payload);
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: typeof args.sessionId === "string" ? args.sessionId : null, interactions: [] });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  const onSelect = vi.fn();
  const onNavigate = vi.fn();
  async function render() {
    const model = projectEntryModelFixture({
      selectedProject: { id: projectId, available: true } as NonNullable<ReturnType<typeof projectEntryModelFixture>["selectedProject"]>,
      selectedChatSession: session, chatEvents: [], chatGovernanceEvents: [], chatVisibleGovernanceEvents: [],
      definitionPlans: [planRecord("plan:original", proposalEventId, { review, fingerprint: save.proposal.fingerprint, currentProposalEventId: null, versionConfirmed: true, createdChange: result.createdChange ?? null })],
      definitionSaveCommands: [save], definitionSaveResults: [result], actionExecutions: [action],
      sessionAgentTurns: [], latestAgentTurn: null, activeAdapterId: "claude", sessionHasActiveTurn: () => false,
      recordInteractionResponse: () => {}, setSelectedChangeId: onSelect, setWorkspaceView: onNavigate,
    });
    await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
      <ChatWorkspace sessionViews={["definition-plan"]} embedded scope="global" changeContext={null} title="创建会话" chatLabel="会话"
        backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
        <ProjectEntryChatContent conversation={model} commands={{ ...projectEntryAgentActionsFixture(), ...projectEntrySessionActionsFixture() }}
          definitionRecovery={{ feedback: null, resume: async () => { throw new Error("Completed save must not resume"); } }} agentPermissionMode="requestApproval"
          setPreferredAgentPermissionMode={() => {}} sessionHasActiveWork={() => false} openAgentSettings={() => {}} openDetailSection={() => {}} publishAction={() => {}} />
      </ChatWorkspace>
    </WorkspaceStoreContext.Provider>, { container: container! });
  }
  function mount() {
    container = document.body.appendChild(document.createElement("div"));
    container.style.height = "700px";

  }
  async function close() {
    await userEvent.click(document.querySelector<HTMLButtonElement>('dialog button[aria-label="关闭"]')!);
    await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());
  }
  async function assertOriginalResult() {
    await vi.waitFor(() => expect(document.querySelector("dialog .definition-save")?.getAttribute("data-command-id")).toBe(save.commandId));
    const dialog = document.querySelector<HTMLDialogElement>("dialog")!;
    expect(dialog.checkVisibility()).toBe(true);
    expect(dialog.querySelector(".definition-review")?.getAttribute("data-proposal-event-id")).toBe(proposalEventId);
    for (const text of [review.description, review.documents.proposal, review.documents.design, review.documents.tasks, review.documents.specs[0]!.content, "完整方案已保存", "Change 已创建；完整方案已保存。"]) {
      await vi.waitFor(() => expect(dialog.textContent).toContain(text));
    }
    expect(dialog.querySelectorAll(".definition-save")).toHaveLength(1);
    expect([...dialog.querySelectorAll("button")].some(button => button.textContent === "确认并创建" || button.textContent === "创建中")).toBe(false);
    return dialog;
  }
  for (const reopen of [false, true]) {
    if (reopen) await cleanupReact();
    mount();
    await render();
    const entry = container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
    await userEvent.click(entry);
    const dialog = await assertOriginalResult();
    if (reopen) {
      await userEvent.click([...dialog.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "打开 Change")!);
      expect(onSelect).toHaveBeenCalledExactlyOnceWith(save.changeId);
      expect(onNavigate).toHaveBeenCalledExactlyOnceWith("detail");
    }
    await close();
  }
  expect(calls).not.toContain("confirm_definition_review");
  expect(calls).not.toContain("create_change");
});
