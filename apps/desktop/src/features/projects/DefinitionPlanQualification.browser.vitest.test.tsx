import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { ipcArguments } from "../../../../../quality/fixtures/tauri/browser-ipc";
import { useProjectScope } from "../../state/project/useProjectStore";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { DefinitionPlanWorkspace } from "../chat/DefinitionPlanWorkspace";
import { DefinitionReviewActions } from "../chat/DefinitionReviewActions";
import { planRecord } from "../chat/definitionPlanTestFixtures";
import { useAgentHistory } from "./useAgentHistory";
import type { AgentEventPage, DefinitionMaterialPage, DefinitionQualification } from "../../types/session";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); clearMocks(); });

const proposal = (name: string) => planRecord(name, name + ":v1", {
  fingerprint: name + ":fp", review: {
    version: 1, locale: "zh-CN", title: name, description: name + "的精确正文",
    documents: { proposal: "提案", design: "设计", tasks: "任务", specs: [] },
  },
});
const eligible: DefinitionQualification = {
  proposalEventId: "A:v1", fingerprint: "A:fp", state: "eligible", reason: null, basis: "basis:A", diagnostics: [],
};
const materials = (...names: string[]): DefinitionMaterialPage => ({
  definitionPlans: names.map(proposal), governanceEvents: [], governanceReadThroughSequence: null,
  definitionSaveCommands: [], definitionSaveResults: [],
});
const transcript: AgentEventPage = {
  messages: [], messageRevisions: {}, historySnapshotGeneration: 1, steeringBoundaries: [],
  beforeCursor: null, hasMore: false, history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
  definitionSaveCommands: [], definitionSaveResults: [],
};

async function surface(id: string, readMaterials: () => Promise<DefinitionMaterialPage>,
  readQualification: (args: Record<string, unknown>) => Promise<DefinitionQualification>) {
  const projectId = "qualification-project:" + id;
  const session = agentSessionFixture({ id, projectId, adapter: "codex", status: "connected", sessionSpace: "changes", subject: null });
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  const onSubmit = vi.fn(async () => {});
  mockIPC((command, payload) => {
    const args = ipcArguments(payload);
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: id, epoch: "e" });
    if (command === "list_agent_events") return transcript;
    calls.push({ command, args });
    if (command === "read_definition_materials") return readMaterials();
    if (command === "read_definition_qualification") return readQualification(args);
    throw new Error("Unexpected IPC: " + command);
  }, { shouldMockEvents: true });
  function Reader() {
    const history = useAgentHistory({ projectScope: useProjectScope(projectId), session,
      enabled: true, visibleSessionId: () => id, refreshKey: id, onGovernanceRead: async () => {} });
    return <ChatWorkspace projectPlanEntry={{ available: true, retry: () => {} }}
      sessionViews={["definition-plan"]} scope="global" changeContext={null} title="资格会话" chatLabel="会话"
      backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={history.definitionPlans} identity={id} locale="zh-CN"
        materialRead={history.materialRead} retainMaterials={history.retainMaterials} retryMaterials={history.retryMaterials}
        refreshMaterials={history.refreshMaterials}
        renderActions={(eventId, review, placement) => <DefinitionReviewActions proposalEventId={eventId} review={review} placement={placement ?? "positioned"}
          projectPlan={history.definitionPlans.find(plan => plan.latestProposalEventId === eventId)}
          projectId={projectId} sessionId={id} commands={history.definitionSaveCommands} results={history.definitionSaveResults}
          actions={[]} onOpenChange={() => {}} creatingChange locale="zh-CN" recoveryFeedback={null} onResume={async () => {}} onSubmit={onSubmit} />}>
        <output data-testid="material-state">{history.materialRead.loading ? "loading" : history.materialRead.loaded ? "loaded" : "unread"}</output>
        <output data-testid="qualification-state">{history.definitionPlans[0]?.reviewReason ?? "settled"}</output>
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }
  await render(<Reader />);
  const entry = () => document.querySelector<HTMLButtonElement>(".definition-plan-entry button")!;
  const dialog = () => document.querySelector<HTMLDialogElement>("dialog[open]");
  const button = (label: string) => [...(dialog()?.querySelectorAll("button") ?? [])].find(node => node.textContent === label || node.getAttribute("aria-label") === label);
  const field = () => dialog()?.querySelector<HTMLTextAreaElement>(".plan-confirmation-card textarea");
  return { calls, onSubmit, projectId, entry, dialog, button, field,
    open: () => userEvent.click(entry()),
    close: () => userEvent.click(button("关闭")!),
    materialState: () => document.querySelector('[data-testid="material-state"]')?.textContent,
    qualificationState: () => document.querySelector('[data-testid="qualification-state"]')?.textContent,
    qualifications: () => calls.filter(call => call.command === "read_definition_qualification").map(call => call.args),
  };
}

test("后台正文读失败保留原确认控件与焦点，资格复检独立结算", async () => {
  const reads = vi.fn<() => Promise<DefinitionMaterialPage>>().mockResolvedValue(materials("A"));
  const reread = Promise.withResolvers<DefinitionMaterialPage>();
  reads.mockResolvedValueOnce(materials("A")).mockReturnValueOnce(reread.promise);
  const recheck = Promise.withResolvers<DefinitionQualification>();
  const qualify = vi.fn<(args: Record<string, unknown>) => Promise<DefinitionQualification>>()
    .mockResolvedValueOnce(eligible).mockReturnValueOnce(recheck.promise);
  const h = await surface("material-failure", reads, qualify);
  await h.open();
  await expect.poll(() => h.button("确认并创建")?.disabled).toBe(false);
  const approve = h.button("确认并创建");
  approve!.focus();
  expect(document.activeElement).toBe(approve);

  window.dispatchEvent(new Event("focus"));
  await expect.poll(() => reads.mock.calls.length).toBe(2);
  expect(document.activeElement).toBe(approve);
  reread.reject({ code: 500, message: "后台正文读失败", data: { errorId: "material-failure" } });
  await expect.poll(() => h.dialog()?.textContent).toContain("后台正文读失败");
  expect(h.dialog()?.textContent).toContain("A的精确正文");
  expect(h.dialog()?.textContent).not.toContain("自定义");
  expect(h.button("确认并创建")).toBe(approve);
  expect(approve?.disabled).toBe(false);
  expect(h.qualifications()).toEqual([{ projectId: h.projectId, proposalEventId: "A:v1" }]);
  console.info("definition-material-failure-retained-controls", JSON.stringify({
    approvalFocused: document.activeElement === approve, approvalDisabled: approve?.disabled, qualifications: h.qualifications(),
  }));

  await userEvent.click(h.button("重试")!);
  await expect.poll(h.qualifications).toHaveLength(2);
  expect(h.dialog()?.textContent).not.toContain("后台正文读失败");
  expect(h.dialog()?.textContent).toContain("资格可能已陈旧");
  recheck.resolve({ ...eligible, state: "unavailable", reason: "target-conflict", diagnostics: [{ message: "目标资格诊断" }] });
  await expect.poll(() => approve?.disabled).toBe(true);
  expect(h.dialog()?.textContent).toContain("目标资格诊断");
  expect(h.button("确认并创建")).toBe(approve);
  expect(h.onSubmit).not.toHaveBeenCalled();
  console.info("definition-qualification-material-failure", JSON.stringify({ materialReads: reads.mock.calls.length, qualifications: h.qualifications(), approvalDisabled: approve?.disabled }));
});

test("关窗后正文迟到时不读取资格，重开才核对精确提案", async () => {
  const initial = Promise.withResolvers<DefinitionMaterialPage>();
  const reads = vi.fn<() => Promise<DefinitionMaterialPage>>()
    .mockReturnValueOnce(initial.promise).mockResolvedValue(materials("A"));
  const h = await surface("close-before-material", reads, async () => eligible);
  await h.open();
  await expect.poll(h.materialState).toBe("loading");
  await h.close();
  expect(h.dialog()).toBeNull();
  expect(document.activeElement).toBe(h.entry());
  initial.resolve(materials("A"));
  await expect.poll(h.materialState).toBe("loaded");
  expect(h.qualifications()).toEqual([]);
  expect(h.dialog()).toBeNull();

  await h.open();
  await expect.poll(() => h.button("确认并创建")?.disabled).toBe(false);
  expect(h.dialog()?.textContent).toContain("A的精确正文");
  expect(h.calls).toEqual([
    { command: "read_definition_materials", args: { sessionId: "close-before-material" } },
    { command: "read_definition_materials", args: { sessionId: "close-before-material" } },
    { command: "read_definition_qualification", args: { projectId: h.projectId, proposalEventId: "A:v1" } },
  ]);
  console.info("definition-qualification-after-reopen", JSON.stringify(h.calls));
});

test("关窗释放排队资格读取，已经发出的资格请求仍由原提案结算", async () => {
  const inFlight = Promise.withResolvers<DefinitionQualification>();
  const h = await surface("close-before-queued-qualification", async () => materials("A", "B"), () => inFlight.promise);
  await h.open();
  await expect.poll(h.qualifications).toEqual([{ projectId: h.projectId, proposalEventId: "A:v1" }]);
  expect(h.button("确认并创建")?.disabled).toBe(true);
  await h.close();
  inFlight.resolve(eligible);
  await expect.poll(h.qualificationState).toBe("settled");
  expect(h.qualifications()).toEqual([{ projectId: h.projectId, proposalEventId: "A:v1" }]);
  console.info("definition-qualification-closed-queue", JSON.stringify(h.calls));
});
