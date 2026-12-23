import { planRecord } from "../../../apps/desktop/src/features/chat/definitionPlanTestFixtures.ts";
import { useActionPresentation } from "../../../apps/desktop/src/features/actions/actionPresentation.ts";
import { beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render as renderReact } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { sessionRealtimeSnapshot } from "../../fixtures/data/session-realtime.ts";
import { ChatWorkspace } from "../../../apps/desktop/src/features/chat/ChatWorkspace.tsx";
import { DefinitionPlanWorkspace } from "../../../apps/desktop/src/features/chat/DefinitionPlanWorkspace.tsx";
import { DefinitionReviewActions } from "../../../apps/desktop/src/features/chat/DefinitionReviewActions.tsx";
import { DefinitionSaveContent } from "../../../apps/desktop/src/features/chat/DefinitionSaveContent.tsx";
import { ActionExecutionCard } from "../../../apps/desktop/src/features/chat/ActionExecutionCard.tsx";
import { CreatedChangeCard } from "../../../apps/desktop/src/features/chat/CreatedChangeCard.tsx";
import { ChatTurnCapabilities } from "../../../apps/desktop/src/features/chat/ChatTurnCapabilities.tsx";
import { AgentInteraction } from "../../../apps/desktop/src/features/chat/AgentInteraction.tsx";
import { ChangeRuntimePanel } from "../../../apps/desktop/src/features/projects/ChangeRuntimePanel.tsx";
import { actionExecutionFixture, agentTurnFixture, changeFixture } from "../../fixtures/data/domain-data.ts";
import { locales, type Locale } from "../../../apps/desktop/src/i18n/locales.ts";
import type { DefinitionReview as Review } from "../../../apps/desktop/src/lib/definitionReview.ts";
import type { DefinitionSaveCommand } from "../../../apps/desktop/src/types/session.ts";
import type { AgentInteractionRequest } from "../../../apps/desktop/src/types/agentInteraction.ts";
import type { RegisteredPreviewCapture } from "../../../apps/desktop/src/types/runtime.ts";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";

function ActionPresentationProbe() {
  const value = useActionPresentation();
  return <output data-testid="action-presentation">{JSON.stringify(value)}</output>;
}


let container: HTMLDivElement | undefined;
const submit = vi.fn(async () => {}), resume = vi.fn(async () => {}), openChange = vi.fn();
const projectId = "accessibility-project", sessionId = "accessibility-session";
const long = Array.from({ length: 35 }, (_, i) => `第 ${i + 1} 段：正文保持完整，阅读操作不得触发领域命令。`).join("\n\n");
const review: Review = { version: 1, locale: "zh-CN", title: "完整方案标题", destinationRef: "release/verified-target", description: "独立说明首段。\n\n独立说明末段。",
  documents: { proposal: `## 方案开头\n${long}\n\n方案末尾唯一标记`, specs: [{ capability: "agent-conversation", content: `### Requirement: 完整读取\n系统 SHALL 保留完整正文。\n\n${long}\n\n需求末尾唯一标记` }], design: `## 设计\n${long}\n\n设计末尾唯一标记`, tasks: `- [ ] 任务首项\n\n${long}\n\n任务末尾唯一标记` } };

beforeEach(() => async () => {
  container = undefined;
   vi.clearAllMocks();
  delete document.documentElement.dataset.theme;
  document.documentElement.style.removeProperty("--appearance-ui-size");
  await page.viewport(800, 600);
});
async function mount(value: React.ReactNode) {
  container ??= document.body.appendChild(document.createElement("div"));

  (await renderReact(value, { container: container! }));
}
function record(id: string, content: Review = review) {
  return planRecord("plan:" + id, id + ":proposal", { review: content, fingerprint: "fingerprint:" + id });
}
async function reader(events: ReturnType<typeof record>[], current: string | null, identity: string, active = true, command?: DefinitionSaveCommand) {
  const execution = actionExecutionFixture({ id: "failed-save", projectId, sessionId, kind: "defineChange", status: "failed", steps: [
    { key: "prepareWorkspace", status: "completed", startedAtMs: 1000, finishedAtMs: 2000 },
    { key: "writeDocuments", status: "failed", dependsOn: ["prepareWorkspace"] },
    { key: "writeProposal", parentKey: "writeDocuments", status: "failed", detail: "精确写入失败", diagnostic: { code: 12345, message: "保留失败诊断", data: { technicalDetail: "写入 proposal.md 返回权限失败", module: "definition", scenario: "write" } } },
  ] });
  await mount(<ChatWorkspace sessionViews={events.length || command ? ["definition-plan", "subsessions"] : ["subsessions"]} active={active} scope="global" changeContext={null} title="长方案读取" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <DefinitionPlanWorkspace records={events.map(item => ({ ...item, currentProposalEventId: current }))} identity={identity} locale="zh-CN"
      onAbandon={async () => {}} renderActions={(id, value, placement, decision) => command ? <><DefinitionSaveContent projectId={projectId} sessionId={sessionId} command={command} actions={[execution]} results={[]} locale="zh-CN" feedback={null} onResume={resume} onOpenChange={openChange} />{decision}</>
        : <DefinitionReviewActions proposalEventId={id} review={value} placement={placement ?? "positioned"} decision={decision} projectPlan={events.find(item => item.latestProposalEventId === id)} projectId={projectId} sessionId={sessionId}
          commands={[]} actions={[]} results={[]} onOpenChange={openChange} locale="zh-CN" recoveryFeedback={null} onResume={resume} onSubmit={submit} />}>
      <ActionPresentationProbe /><textarea aria-label="普通草稿" defaultValue="阅读前的独立草稿" />
      <div style={{ height: 1200 }}>会话滚动区域</div>
    </DefinitionPlanWorkspace>
  </ChatWorkspace>);
}
function required<T extends Element = HTMLElement>(selector: string): T {
  const node = document.querySelector<T>(selector);
  if (!node) throw new Error(`Missing ${selector}`);
  return node;
}
async function focusByTab(target: Element) {
  for (let i = 0; i < 70; i++) {
    if (document.activeElement === target) return;
    await userEvent.tab();
  }
  throw new Error(`Keyboard did not reach ${target.outerHTML}`);
}
function visible(node: Element) {
  const rect = node.getBoundingClientRect();
  expect(rect.width).toBeGreaterThan(0);
  expect.soft(rect.left).toBeGreaterThanOrEqual(-1);
  expect.soft(rect.right).toBeLessThanOrEqual(window.innerWidth + 1);
  expect.soft(rect.top).toBeGreaterThanOrEqual(-1);
  expect.soft(rect.bottom).toBeLessThanOrEqual(window.innerHeight + 1);
  const tabs = node.closest(".document-tabs");
  if (tabs) {
    const frame = tabs.getBoundingClientRect();
    console.info("keyboard-tab-geometry", JSON.stringify({ text: node.textContent, left: rect.left, right: rect.right, frameLeft: frame.left, frameRight: frame.right, scrollLeft: tabs.scrollLeft, scrollWidth: tabs.scrollWidth, clientWidth: tabs.clientWidth }));
    expect.soft(rect.left).toBeGreaterThanOrEqual(frame.left - 1);
    expect.soft(rect.right).toBeLessThanOrEqual(frame.right + 1);
  }
}
async function openEntry() {
  const entry = required<HTMLButtonElement>('[aria-haspopup="dialog"]');
  await focusByTab(entry); await userEvent.keyboard("{Enter}");
  await expect.poll(() => document.querySelector("dialog")?.open).toBe(true);
  return entry;
}
function noDomainCalls() { expect(submit).not.toHaveBeenCalled(); expect(resume).not.toHaveBeenCalled(); expect(openChange).not.toHaveBeenCalled(); }

test("窄窗中方案页签可横向切换，完整 ID 可换行，操作区仅一条分隔线", async () => {
  const events = Array.from({ length: 9 }, (_, i) => record(`${i}-${"abcdef".repeat(16)}`, {
    ...review, title: `审阅方案 ${i + 1}`,
  }));
  await page.viewport(360, 640);
  await reader(events, events[0]!.latestProposalEventId, "narrow-plans");
  const entry = await openEntry();
  const tabs = required<HTMLElement>('[role="tablist"][aria-label="会话方案"]');
  expect(document.activeElement).toBe(tabs.querySelector('[aria-selected="true"]'));
  for (const theme of ["light", "dark"]) {
    document.documentElement.dataset.theme = theme;
    await userEvent.keyboard("{End}");
    expect(document.activeElement?.textContent).toBe("方案9");
    visible(document.activeElement!);
    const readingSurface = required(".definition-plan-dialog__surface");
    const selectedTabStyle = getComputedStyle(document.activeElement!);
    expect(selectedTabStyle.backgroundColor).toBe(getComputedStyle(readingSurface).backgroundColor);
    expect(selectedTabStyle.borderBottomColor).toBe(getComputedStyle(readingSurface).backgroundColor);
    expect(tabs.scrollLeft).toBeGreaterThan(0);
    const id = required("dialog header small");
    expect(id.textContent).toBe(events[8]!.planId);
    visible(id);
    expect(id.scrollWidth).toBeLessThanOrEqual(id.clientWidth + 1);
    await userEvent.keyboard("{Home}");
  }
  const actions = page.getByRole("region", { name: locales["zh-CN"].planConfirmationAria }).element();
  expect(getComputedStyle(actions).borderTopWidth).toBe("1px");
  expect(getComputedStyle(required(".plan-confirmation-card footer")).borderTopWidth).toBe("0px");
  expect(actions.textContent).not.toContain(locales["zh-CN"].planConfirmationTitle);
  for (const text of ["确认并保存方案", "自定义", "放弃方案"]) {
    expect([...actions.querySelectorAll("button")].some(button => button.textContent === text)).toBe(true);
  }
  await userEvent.keyboard("{Escape}");
  expect(document.activeElement).toBe(entry);
  noDomainCalls();
});

test("long proposal permits keyboard tabs, exact progress entry and focus restoration without commands", async () => {
  const event = record("keyboard");
  await reader([event], "keyboard:proposal", "keyboard-reader");
  const entry = await openEntry();
  const first = required('.definition-review [role="tab"]');
  await focusByTab(first);
  for (let i = 0; i < 6; i++) {
    const tab = required('.definition-review [role="tab"][aria-selected="true"]');
    expect(document.activeElement).toBe(tab); visible(tab);
    await userEvent.keyboard("{ArrowRight}");
  }
  const confirm = [...document.querySelectorAll("button")].find(node => node.textContent === "确认并保存方案")!;
  expect(confirm).toBeDefined(); await focusByTab(confirm); visible(confirm);
  expect(required(".definition-plan-dialog__scroll").scrollTop).toBeGreaterThan(0);
  await userEvent.keyboard("{Escape}");
  await expect.poll(() => document.querySelector("dialog")).toBeNull();
  expect(document.activeElement).toBe(entry); noDomainCalls();

  const command: DefinitionSaveCommand = { eventId: "save-event", commandId: "keyboard-command", lastError: null, proposal: { eventId: "keyboard:proposal", review, fingerprint: "exact" }, basis: { changeRevision: 1, workspaceHead: "head" }, actionExecutionId: "failed-save", changeId: null };
  await reader([event], "keyboard:proposal", "keyboard-reader", true, command);
  await openEntry();
  const progress = [...document.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "查看保存进度")!;
  expect(progress).toBeDefined();
  await focusByTab(progress); visible(progress); await userEvent.keyboard("{Enter}");
  expect(JSON.parse(document.querySelector('[data-testid="action-presentation"]')!.textContent!)).toMatchObject({ projectId, commandId: command.commandId,
    definition: { kind: "save", sessionId, busy: false, readOnOpen: true } });
  await userEvent.keyboard("{Escape}");
  expect(document.activeElement).toBe(entry); noDomainCalls();
});

test("overview preserves the complete proposal and description", async () => {
  const id = "interrupted-material", event = record(id);
  await reader([event], `${id}:proposal`, "material-reader"); await openEntry();
  expect(required("dialog").textContent!.split(review.title!).length - 1).toBe(1);
  expect(required(".definition-plan-dialog__header code").textContent).toBe(review.destinationRef);
  expect(required('.definition-review [role="tabpanel"]').textContent).not.toContain(review.destinationRef);
  for (const text of ["独立说明首段。", "独立说明末段。", "方案末尾唯一标记", "需求末尾唯一标记", "设计末尾唯一标记", "任务末尾唯一标记"]) {
    expect(required('.definition-review [role="tabpanel"]').textContent).toContain(text);
  }
  for (const paragraph of long.split("\n\n")) {
    expect(required('.definition-review [role="tabpanel"]').textContent!.split(paragraph).length - 1).toBe(4);
  }
  const description = [...document.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(node => node.textContent === locales["zh-CN"].definitionReviewDescription)!;
  await focusByTab(description.closest('[role="tablist"]')!.querySelector('[aria-selected="true"]')!);
  await userEvent.keyboard("{ArrowRight}");
  expect(document.activeElement).toBe(description);
  expect(required('.definition-review [role="tabpanel"]').textContent).toBe("独立说明首段。\n独立说明末段。");
  await userEvent.keyboard("{Escape}");

});

test.each(["historical", "validated"] as const)("empty requirements retain the %s proposal qualification", async state => {
  const id = "interrupted-material";
  const empty = { ...review, documents: { ...review.documents, specs: [] } };
  await reader([{ ...record(id, empty), currentProposalEventId: state === "validated" ? id + ":proposal" : null }], state === "validated" ? `${id}:proposal` : null, `material-${state}`);
  await openEntry();
  const selected = required('.definition-review [role="tab"][aria-selected="true"]');
  await focusByTab(selected);
  await userEvent.keyboard("{ArrowRight}{ArrowRight}{ArrowRight}");
  expect(document.activeElement?.textContent).toBe(locales["zh-CN"].definitionReviewRequirements);
  expect(required('.definition-review [role="tabpanel"]').textContent).toContain(locales["zh-CN"].definitionReviewNoSpecs);
  expect(document.querySelector(".skeleton, [aria-busy='true']")).toBeNull();
  const confirm = [...document.querySelectorAll("button")].find(node => node.textContent === "确认并保存方案");
  expect(Boolean(confirm && !confirm.disabled)).toBe(state === "validated");
  expect(required(".definition-review").getAttribute("data-proposal-event-id")).toBe(`${id}:proposal`);
  await userEvent.keyboard("{Escape}");
});

test("no material entry opens without Host admission", async () => {
  await reader([], null, "no-host-admission");
  expect(document.querySelector('[aria-haspopup="dialog"]')).toBeNull();
  await userEvent.keyboard("{Enter} ");
  expect(document.querySelector(".definition-review")).toBeNull();
  expect(document.querySelector("dialog")).toBeNull(); noDomainCalls();
});

test("hidden workspace updates preserve the active draft focus and scroll without a modal or domain call", async () => {
  const id = "hidden-reader", event = record(id);
  await reader([event], `${id}:proposal`, id, false);
  const draft = required<HTMLTextAreaElement>("textarea");
  const readingArea = required(".chat-workspace__content");
  readingArea.style.height = "320px";
  readingArea.style.overflowY = "auto";
  draft.focus({ preventScroll: true });
  readingArea.scrollTop = 180;
  const before = readingArea.scrollTop;
  expect(before).toBeGreaterThan(0);
  await reader([event, record("new-hidden-record")], "new-hidden-record:proposal", id, false);
  await new Promise<void>(resolve => requestAnimationFrame(() => resolve()));
  expect(document.activeElement).toBe(draft);
  expect(readingArea.scrollTop).toBe(before);
  expect(draft.value).toBe("阅读前的独立草稿");
  expect(document.querySelector("dialog, [aria-haspopup='dialog']")).toBeNull(); noDomainCalls();
});

function interaction(id: string, locale: Locale, presentation: "modal" | "blocker" = "blocker"): AgentInteractionRequest & { payload: Extract<AgentInteractionRequest["payload"], { kind: "url" }> } {
  const title = locale === "zh-CN" ? "请处理同一请求中的原生辅助功能授权并保留长标题完整显示" : "Resolve native accessibility permission with the original request and a complete long title";
  return { requestId: id, projectId, sessionId, turnId: "turn", processed: false, revision: presentation === "modal" ? 1 : 2, presentation,
    payload: { kind: "url", arguments: { message: title, url: "https://example.com/verify" } } };
}
const readImage = async () => "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="120" height="30"><text x="1" y="20">fixture image</text></svg>');
async function consumers(locale: Locale, requestId: string) {
  const title = locale === "zh-CN" ? "这是同一真实消费者所展示的很长创建标题与完整目标说明" : "A complete long created change title retained by the real consumer without clipping";
  const change = changeFixture({ id: "layout-change", projectId, stage: "Ready", title });
  const turn = agentTurnFixture({ id: "layout-turn", sessionId, eventId: "confirmed", actionExecutionId: "layout-action", status: "completed", phase: "terminal", startedAtMs: 1 });
  const readyBasis = { projectId, changeId: change.id, sourceTurnId: turn.id, revision: change.revision, title };
  const captures: RegisteredPreviewCapture[] = [{ projectId, changeId: change.id, attemptId: "attempt", sourceServiceId: "fixture", capture: { id: "capture", route: "/", filePath: "/fixture.png", createdAtMs: 1, sourceTurnId: turn.id, evidenceRationale: title, requirementKeys: [title] } }];
  await mount(<main style={{ width: "100%", maxWidth: 720, margin: "auto", padding: 12, boxSizing: "border-box" }}>
    <ActionExecutionCard execution={actionExecutionFixture({ id: "layout-running", projectId, kind: "defineChange", status: "failed", steps: [{ key: "writeDocuments", status: "failed", detail: title }] })} locale={locale} />
    <div data-consumer="short"><CreatedChangeCard result={{ id: "short", projectId, title: "短回执", introduction: "完成" }} locale={locale} onOpen={openChange} /></div>
    <div data-consumer="long"><CreatedChangeCard result={{ id: "long", projectId, title, introduction: `${title}\n\n${title.repeat(5)}` }} locale={locale} onOpen={openChange} /></div>
    <AgentInteraction projectId={projectId} sessionId={sessionId} locale={locale} />
    <ChatTurnCapabilities turn={turn} sessionId={sessionId} change={change} readyBasis={readyBasis} captures={captures} locale={locale} onOpen={openChange} readImage={readImage} />
    <span data-request={requestId} />
  </main>);
}

test("real execution, created, capture and ready consumers share geometry across themes and languages", async () => {
  let requests: AgentInteractionRequest[] = [];
  let geometrySequence = 1;
  const mutations: string[] = [];
  mockIPC(async command => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture", sequence: geometrySequence - 1, sessionId, interactions: requests });
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_agent_permission_attention") return [];
    if (/^(process|respond|enqueue|submit|create|resume)_/.test(command)) mutations.push(command);
    return null;
  }, { shouldMockEvents: true });
  for (const theme of ["light", "dark"] as const) for (const locale of ["zh-CN", "en-US"] as const) {
    await page.viewport(760, 720);
    document.documentElement.dataset.theme = theme;
    document.documentElement.style.setProperty("--appearance-ui-size", "14px");
    const id = `geometry-${theme}-${locale}`;
    requests = [interaction(id, locale)];
    await emit("sdable-session-realtime", { epoch: "fixture", sequence: geometrySequence++, kind: "interaction", projectId, sessionId, changeId: null, entityId: requests[0]!.requestId, payload: requests[0] });
    await consumers(locale, id);
    await expect.poll(() => document.querySelector(".chat-capture .chat-capability-body img")?.getAttribute("src")).toContain("data:image/svg+xml");
    const cards = [...document.querySelectorAll<HTMLElement>(".sdable-capability-card")];
    expect(cards.length).toBe(5);
    const first = cards[0]!.getBoundingClientRect();
    const firstStyle = getComputedStyle(cards[0]!);
    const bodyFont = getComputedStyle(cards[0]!.querySelector(".sdable-capability-card__body")!).fontSize;
    expect(parseFloat(bodyFont)).toBe(14);
    let titleX: number | undefined, bodyX: number | undefined;
    for (const card of cards) {
      const box = card.getBoundingClientRect(), css = getComputedStyle(card);
      expect(Math.abs(box.width - first.width)).toBeLessThanOrEqual(1);
      expect(css.backgroundColor).toBe(firstStyle.backgroundColor);
      expect(css.borderTopColor).toBe(firstStyle.borderTopColor);
      expect(css.borderRadius).toBe(firstStyle.borderRadius);
      expect(card.scrollWidth).toBeLessThanOrEqual(card.clientWidth + 1);
      const heading = card.querySelector<HTMLElement>(".sdable-capability-card__header strong")!;
      const body = card.querySelector<HTMLElement>(".sdable-capability-card__body")!;
      expect(getComputedStyle(body).fontSize).toBe(bodyFont);
      const contentX = body.getBoundingClientRect().left + parseFloat(getComputedStyle(body).paddingLeft);
      titleX ??= heading.getBoundingClientRect().left; bodyX ??= contentX;
      expect(Math.abs(heading.getBoundingClientRect().left - titleX)).toBeLessThanOrEqual(1);
      expect(Math.abs(contentX - bodyX)).toBeLessThanOrEqual(1);
      for (const node of card.querySelectorAll<HTMLElement>("button, .sdable-capability-card__status, h3, h4")) {
        const bounds = node.getBoundingClientRect();
        expect(bounds.left).toBeGreaterThanOrEqual(box.left - 1);
        expect(bounds.right).toBeLessThanOrEqual(box.right + 1);
        expect(node.scrollWidth).toBeLessThanOrEqual(node.clientWidth + 1);
      }
    }
    const short = required('[data-consumer="short"] .created-change-card').getBoundingClientRect();
    const longer = required('[data-consumer="long"] .created-change-card').getBoundingClientRect();
    expect(short.width).toBe(longer.width); expect(short.height).toBeLessThan(longer.height);
  }
  expect(mutations).toEqual([]); noDomainCalls();
});

test("one IPC request moves from composer modal to chat blocker and remains actionable in Runtime without an original chat anchor", async () => {
  let request = interaction("same-unanchored-request", "zh-CN", "modal");
  const mutations: string[] = [], reads: { sessionId?: unknown; changeId?: unknown }[] = [];
  let sequence = 1;
  mockIPC(async (command, payload) => {
    if (command === "read_session_realtime_snapshot") {
      const args = payload as { sessionId?: string; changeId?: string };
      reads.push(args);
      return sessionRealtimeSnapshot({ epoch: "fixture", sequence: sequence - 1, sessionId: args.sessionId ?? null, changeId: args.changeId ?? null, interactions: [request] });
    }
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_agent_permission_attention") return [];
    if (/^(process|respond|enqueue|submit|create|resume)_/.test(command)) mutations.push(command);
    return null;
  }, { shouldMockEvents: true });
  const change = changeFixture({ id: "blocker-runtime", projectId, stage: "Running", attemptId: null });
  const chat = async () => await mount(<AgentInteraction projectId={projectId} sessionId={sessionId} locale="zh-CN"><textarea aria-label="普通草稿" defaultValue="不受交互切换影响" /></AgentInteraction>);
  await chat();
  await expect.poll(() => document.querySelector(".assistant-input-stack__extension")?.textContent).toContain("原生辅助功能授权");
  expect(document.querySelector(".chat-interaction-cards .runtime-interaction")).toBeNull();
  request = { ...request, presentation: "blocker", revision: 2 };
  await emit("sdable-session-realtime", { epoch: "fixture", sequence: sequence++, kind: "interaction", projectId, sessionId, changeId: null, entityId: request.requestId, payload: request });
  await expect.poll(() => document.querySelector(".chat-interaction-cards .runtime-interaction")?.getAttribute("data-interaction-id"), { timeout: 3000 }).toBe(request.requestId);
  expect(document.querySelector(".assistant-input-stack__extension")).toBeNull();
  expect(required<HTMLTextAreaElement>("textarea[aria-label='普通草稿']").value).toBe("不受交互切换影响");
  expect(document.querySelector(".chat-interaction-cards .runtime-interaction a[href^='#']")).toBeNull();
  const chatButtons = [...required(".chat-interaction-cards .runtime-interaction").querySelectorAll("button")].map(node => node.textContent);
  expect(chatButtons.length).toBeGreaterThan(0);
  await mount(<ChangeRuntimePanel change={change} services={[]} workspacePath={null} revealingWorkspace={false} onOpenWorkspace={openChange} t={locales["zh-CN"]} locale="zh-CN" />);
  await expect.poll(() => document.querySelector(".runtime-interaction")?.getAttribute("data-interaction-id")).toBe(request.requestId);
  expect(required(".runtime-interaction").textContent).toContain(request.payload.arguments.message);
  expect(document.querySelector(".runtime-interaction .sdable-capability-card")).toBeNull();
  expect([...required(".runtime-interaction").querySelectorAll("button")].map(node => node.textContent)).toEqual(chatButtons);
  const action = required<HTMLButtonElement>(".runtime-interaction button");
  await focusByTab(action); expect(action.disabled).toBe(false);
  await chat();
  await expect.poll(() => document.querySelector(".chat-interaction-cards .runtime-interaction")?.getAttribute("data-interaction-id")).toBe(request.requestId);
  expect(reads.some(read => read.sessionId === sessionId)).toBe(true);
  expect(reads.some(read => typeof read.changeId === "string")).toBe(true);
  expect(mutations).toEqual([]); noDomainCalls();
});
