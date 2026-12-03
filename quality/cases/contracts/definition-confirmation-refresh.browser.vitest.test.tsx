import { planRecord } from "../../../apps/desktop/src/features/chat/definitionPlanTestFixtures.ts";
import { beforeEach, expect, test } from "vitest";
import { render } from "vitest-browser-react/pure";
import { flushSync } from "react-dom";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../fixtures/tauri/browser-ipc.ts";
import { sessionRealtimeSnapshot } from "../../fixtures/data/session-realtime.ts";
import { useAgentHistory } from "../../../apps/desktop/src/features/projects/useAgentHistory.ts";
import { useProjectEntrySessionActions } from "../../../apps/desktop/src/features/projects/useProjectEntrySessionActions.tsx";
import { projectEntryModelFixture } from "../application/fixtures/project-entry-model.ts";
import { projectEntryLifecycleActionsFixture, projectEntryProjectActionsFixture } from "../application/fixtures/project-entry-actions.ts";
import { agentSessionFixture } from "../../fixtures/data/domain-data.ts";
import { useProjectScope } from "../../../apps/desktop/src/state/project/useProjectStore.ts";
import { ChatWorkspace } from "../../../apps/desktop/src/features/chat/ChatWorkspace.tsx";
import { DefinitionPlanWorkspace } from "../../../apps/desktop/src/features/chat/DefinitionPlanWorkspace.tsx";
import { DefinitionReviewActions } from "../../../apps/desktop/src/features/chat/DefinitionReviewActions.tsx";
import { definitionAdjustmentDraft } from "../../../apps/desktop/src/features/chat/PlanConfirmationCard.tsx";
import type { AgentEventPage } from "../../../apps/desktop/src/types/session.ts";
import "../../../apps/desktop/src/styles/app.scss";

const review = (n: number) => ({ version: 1 as const, locale: "zh-CN" as const, title: `方案${n}`, description: `正文${n}`, documents: { proposal: `提案${n}`, specs: [], design: "设计", tasks: "任务" } });
function page(n: number): AgentEventPage { return { messages: [], messageRevisions: {}, beforeCursor: null, hasMore: false, historySnapshotGeneration: n, history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [] }; }
let container: HTMLElement | undefined;
let scope: ReturnType<typeof useProjectScope> | undefined;
beforeEach(() => async () => {
  await expect.poll(() => scope?.canRelease() ?? true).toBe(true); container = undefined; scope = undefined;
});
function button(text: string) { const node = [...document.querySelectorAll<HTMLButtonElement>("button")].find(x => x.textContent === text); if (!node) throw new Error(`Missing ${text}`); flushSync(() => node.click()); }
function open() { const node = container!.querySelector<HTMLButtonElement>('[aria-haspopup="dialog"]')!; flushSync(() => node.click()); }
async function mount() {
  const projectId = `refresh-project:${crypto.randomUUID()}`;
  const session = agentSessionFixture({ id: `session:${crypto.randomUUID()}`, projectId, adapter: "codex", status: "connected", sessionSpace: "changes", subject: null, providerSessionId: "provider", providerWorkspace: "/fixture" });
  let history!: ReturnType<typeof useAgentHistory>;
  let current = 1, delay = false, release: (() => void) | undefined;
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  mockIPC((command, payload) => {
    const args = ipcArguments(payload); calls.push({ command, args });
    if (command === "list_agent_events") return page(current);
    if (command === "read_definition_materials") {
      const snapshot = page(current);
      const material = { governanceEvents: snapshot.governanceEvents, governanceReadThroughSequence: null,
        definitionPlans: [planRecord("plan:fixture", "proposal:" + current, { review: review(current), fingerprint: `fingerprint:${current}`, submissionEventId: `submission:${current}` })],

        definitionSaveCommands: snapshot.definitionSaveCommands, definitionSaveResults: snapshot.definitionSaveResults,
      };
      if (delay) { delay = false; return new Promise(resolve => { release = () => resolve(material); }); }
      return material;
    }
    if (command === "read_definition_qualification") {
      const proposal = args.proposalEventId as string;
      return { proposalEventId: proposal, fingerprint: `fingerprint:${proposal.split(":")[1] ?? "1"}`, state: "eligible", reason: null, basis: "fixture", diagnostics: [] };
    }
    if (command === "confirm_definition_review") return { kind: "stateChanged", planId: "plan", proposalEventId: "proposal:1", reason: "superseded" };
    if (command === "list_agent_turns" || command === "get_agent_permission_attention") return [];
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: session.id });
    if (command === "list_session_messages") return { paused: false, error: null, messages: [] };
    if (command === "get_projection_invalidation_revision") return 0;
    throw new Error(`Unexpected ${command}`);
  }, { shouldMockEvents: true });
  function Surface() {
    const projectScope = useProjectScope(projectId);
    scope = projectScope;
    history = useAgentHistory({ projectScope, session, enabled: true, refreshKey: session.id, visibleSessionId: () => session.id, onGovernanceRead: async () => {} });
    const model = projectEntryModelFixture({ projectScope, selectedProject: null, selectedProjectIdRef: { current: projectId }, selectedChatSession: session, selectedChatSessionIdRef: { current: session.id }, refreshDefinitionMaterials: history.refreshMaterials });
    const actions = useProjectEntrySessionActions({ ...model, ...projectEntryLifecycleActionsFixture(), ...projectEntryProjectActionsFixture(), getAgentPermissionMode: () => "requestApproval" });
        return <ChatWorkspace sessionViews={["definition-plan"]} scope="global" changeContext={null} title="会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={history.definitionPlans} identity={`${projectId}:${session.id}`} locale="zh-CN" materialRead={history.materialRead} retainMaterials={history.retainMaterials} retryMaterials={history.retryMaterials} refreshMaterials={history.refreshMaterials}
        renderActions={(id, value, placement) => <DefinitionReviewActions proposalEventId={id} review={value} placement={placement ?? "positioned"} projectPlan={history.definitionPlans.find(plan => plan.latestProposalEventId === id)} projectId={projectId} sessionId={session.id} commands={history.definitionSaveCommands} results={history.definitionSaveResults} actions={[]} onOpenChange={() => {}} locale="zh-CN" recoveryFeedback={null} onResume={async () => {}} onSubmit={(plan, proposal, fingerprint, content, approved, target) => actions.submitPlanConfirmation(plan, proposal, fingerprint, content, { model: "fixture", reasoningEffort: null, serviceTier: null }, approved, target)} />} >{null}</DefinitionPlanWorkspace>
    </ChatWorkspace>;
  }
  function Peer() {
    const projectScope = useProjectScope(projectId);
    useAgentHistory({ projectScope, session, enabled: true, refreshKey: session.id, visibleSessionId: () => session.id, onGovernanceRead: async () => {} });
    return null;
  }
  const view = await render(<Surface />);
  container = view.container;
  const reads = () => calls.filter(call => call.command === "read_definition_materials").length;
  return { session, projectId, calls, reads, history: () => history, hold: () => { delay = true; }, change: () => { current = 2; }, release: () => { if (!release) throw new Error("No pending read"); release(); }, detach: () => view.rerender(null), reenterShared: () => view.rerender(<><Surface /><Peer /></>) };
}
async function ready(h: Awaited<ReturnType<typeof mount>>) { await expect.poll(() => h.history().definitionPlans?.[0]?.currentProposalEventId).toBe("proposal:1"); await expect.poll(() => h.history().materialRead.loading).toBe(false); open(); await expect.poll(() => h.history().materialRead.loading).toBe(false); }
function draft() { button("自定义"); const node = document.querySelector<HTMLTextAreaElement>(".plan-confirmation-card textarea")!; Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(node, "旧稿意见"); flushSync(() => node.dispatchEvent(new Event("input", { bubbles: true }))); }
async function updated(h: Awaited<ReturnType<typeof mount>>, before: number) { h.release(); await expect.poll(() => h.history().definitionPlans?.[0]?.currentProposalEventId).toBe("proposal:2"); expect(h.reads()).toBe(before + 2); expect(document.querySelector(".definition-review")?.getAttribute("data-proposal-event-id")).toBe("proposal:2"); expect(definitionAdjustmentDraft(`${h.projectId}:${h.session.id}:proposal:1`)).toBe("旧稿意见"); expect(document.body.textContent).not.toContain("切换到当前方案"); }

test("过时确认在旧材料读取中要求追读且不重放保存", async () => { const h = await mount(); await ready(h); draft(); h.hold(); const before = h.reads(); void h.history().refreshMaterials(); await expect.poll(h.reads).toBe(before + 1); h.change(); button("确认并保存方案"); await expect.poll(() => h.calls.filter(x => x.command === "confirm_definition_review").length).toBe(1); await updated(h, before); expect(h.calls.filter(x => x.command === "confirm_definition_review")).toHaveLength(1); });
test("重开方案时在途旧读取之后追读持久变化", async () => { const h = await mount(); await ready(h); draft(); flushSync(() => document.querySelector<HTMLButtonElement>('.definition-plan-dialog button[aria-label="关闭"]')!.click()); h.hold(); const before = h.reads(); void h.history().refreshMaterials(); await expect.poll(h.reads).toBe(before + 1); h.change(); open(); await updated(h, before); expect(h.calls.filter(x => x.command === "confirm_definition_review")).toHaveLength(0); });
test("材料在途时卸载并重入会追读，多个消费者不额外读取", async () => {
  const h = await mount(); await ready(h);
  h.hold(); const before = h.reads(); void h.history().refreshMaterials();
  await expect.poll(h.reads).toBe(before + 1);
  await h.detach(); h.change(); await h.reenterShared();
  expect(h.reads()).toBe(before + 1);
  h.release();
  await expect.poll(() => h.history().definitionPlans?.[0]?.currentProposalEventId).toBe("proposal:2");
  await expect.poll(() => h.history().materialRead.loading).toBe(false);
  expect(h.reads()).toBe(before + 2);
  expect(h.calls.filter(x => x.command === "confirm_definition_review")).toHaveLength(0);
});
