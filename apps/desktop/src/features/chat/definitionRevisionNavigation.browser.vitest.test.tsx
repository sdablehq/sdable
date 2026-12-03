import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { ChatWorkspace } from "./ChatWorkspace";
import { useDefinitionPlans, type DefinitionPlanReader } from "./DefinitionPlanContext";
import { DefinitionPlanWorkspace } from "./DefinitionPlanWorkspace";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { AgentTurn, SessionEvent } from "../../types/session";


let container: HTMLDivElement | undefined;
let observed: DefinitionPlanReader | null;
function ObserveReader() { observed = useDefinitionPlans(); return null; }
function showRevisionDescription(scope: ParentNode = document) {
  [...scope.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(tab => tab.textContent === "描述")?.click();
}
afterEach(async () => { await cleanupReact();  clearMocks(); });

test("fixed entry reads latest revision and retired anchors never reopen history", async () => {
  const revision = (id: string, number: number, description: string): AgentInteractionRequest => ({ requestId: id, projectId: "revision-navigation", sessionId: "s", turnId: `t${number}`, revision: 1, presentation: "blocker", processed: false, payload: { kind: "definitionRevision", arguments: { proposalRevision: number, proposalFingerprint: `p${number}`, submissionFingerprint: `f${number}` } }, definitionProposal: { description, actionable: true, unavailableReason: null } });
  const old = { ...revision("old", 1, "original proposal body"), sourceAnchor: { assistantEventId: "assistant:t1", afterPartId: "tool" } };
  const replacement = revision("new", 2, "replacement proposal body");
  const current: AgentInteractionRequest = {
    ...replacement, presentation: "modal", processed: true,
    historyText: "old generic receipt text",
    definitionProposal: { ...replacement.definitionProposal!, actionable: false, decision: "decline" },
  };
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, changeId: (args as {changeId?: string}).changeId ?? null, interactions: [old, current] });
    if (command === "get_change_interactions") return [old, current];
    if (command === "get_agent_interaction") return [old, current];
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  const event: SessionEvent = { eventId: "assistant:t1", sequence: 1, kind: "assistantMessage", content: "", parts: [{ id: "tool", kind: "toolCall", text: "", toolName: "sdable_propose_definition_revision", arguments: JSON.stringify({ description: "original proposal body" }), argumentsTruncated: false, result: JSON.stringify({ status: "awaitingHumanConfirmation", interactionId: "old", definitionRevision: { revision: 1, proposal: { description: "original proposal body" } } }), resultTruncated: false, actionExecutionId: null, status: "complete" }, { id: "failed-tool", kind: "toolCall", text: "", toolName: "sdable_propose_definition_revision", arguments: "{}", argumentsTruncated: false, result: "unregistered diagnostic", resultTruncated: false, actionExecutionId: null, status: "incomplete" }] };
  const composer: SessionEvent = {
    eventId: "user:t1", sequence: 0, kind: "userMessage", source: "composer",
    content: current.historyText!, parts: [],
  };
  const turn = { id: "t1", sessionId: "s", eventId: event.eventId } as AgentTurn;
  await renderReact(<ChatWorkspace sessionViews={["definition-plan"]} embedded scope="change" changeContext={null} title="test" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive"><DefinitionPlanWorkspace identity="s" locale="zh-CN" currentRevisionNumber={2} revisionSource={{ projectId: "revision-navigation", sessionId: "s" }} revisionEvents={[event]} revisionTurns={[turn]} renderActions={() => null}><ObserveReader /><AssistantThread {...assistantThreadFixtureProps({ projectId: "revision-navigation", sessionId: "s", events: [composer, event], turns: [turn] })} /></DefinitionPlanWorkspace></ChatWorkspace>, { container: container! });
  await vi.waitFor(() => expect(container!.querySelector<HTMLButtonElement>(".definition-plan-entry button")?.disabled).toBe(false));
  container.querySelector<HTMLButtonElement>(".definition-plan-entry button")!.click();
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeTruthy());
  showRevisionDescription();
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("replacement proposal body"));
  document.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!.click();
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());
  expect(container!.querySelector(".definition-plan-anchor")).toBeNull();
  for (const summary of container.querySelectorAll<HTMLElement>(".assistant-activity:not([open]) > summary"))
    await userEvent.click(summary);
  for (const summary of container.querySelectorAll<HTMLElement>(".assistant-activity__item:not([open]) > summary"))
    await userEvent.click(summary);
  for (const summary of container.querySelectorAll<HTMLElement>(".tool-details__raw:not([open]) > summary"))
    await userEvent.click(summary);
  expect(container.textContent).toContain("unregistered diagnostic");
  expect(container.querySelector(".tool-details__raw[open]")).toBeTruthy();
  expect(observed?.revisionSources).toEqual([old.sourceAnchor]);
  expect(container.textContent).toContain("old generic receipt text");
  expect(container.textContent).not.toContain("original proposal body");
  expect(container.textContent).not.toContain("确认采纳");
  container.querySelector<HTMLButtonElement>(".definition-plan-entry button")!.click();
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeTruthy());
  showRevisionDescription();
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("replacement proposal body"));
  expect(document.querySelector("dialog")?.textContent).not.toContain("original proposal body");
  expect(document.querySelector("dialog")?.textContent).toContain("已拒绝");
  expect(document.querySelector("dialog")?.textContent).not.toContain("old generic receipt text");
});

test("unowned revision remains visible and a child revision opens read-only from its exact source", async () => {
  const calls: string[] = [];
  const item: AgentInteractionRequest = { requestId: "child-revision", projectId: "child-project", sessionId: "child", turnId: "child-turn", sourceAnchor: { assistantEventId: "child-event", afterPartId: "child-tool" }, revision: 0, processed: false, presentation: "blocker", payload: { kind: "definitionRevision", arguments: { proposalRevision: 1, proposalFingerprint: "p", submissionFingerprint: "f" } }, definitionProposal: { description: "child original", actionable: true, unavailableReason: null } };
  mockIPC(async (command, args) => { calls.push(command); if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, changeId: (args as {changeId?: string}).changeId ?? null, interactions: [item] }); if (command === "get_change_interactions" || command === "get_agent_interaction") return [item]; if (command === "get_agent_permission_attention") return []; if (command === "list_session_messages") return { messages: [], paused: false, error: null }; if (command === "get_projection_invalidation_revision") return 1; throw new Error(`Unexpected IPC: ${command}`); }, { shouldMockEvents: true });
  const event: SessionEvent = { eventId: "child-event", sequence: 1, kind: "assistantMessage", content: "", parts: [{ id: "child-tool", kind: "toolCall", text: "", toolName: "sdable_propose_definition_revision", arguments: "{}", argumentsTruncated: false, result: JSON.stringify({ status: "awaitingHumanConfirmation", interactionId: item.requestId, proposalRevision: 1 }), resultTruncated: false, actionExecutionId: null, status: "complete" }] };
  const turn = { id: "child-turn", sessionId: "child", eventId: event.eventId } as AgentTurn;
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<ChatWorkspace sessionViews={["definition-plan"]} embedded scope="change" changeContext={null} title="child" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive"><DefinitionPlanWorkspace identity="child" locale="zh-CN" revisionEvents={[event]} revisionTurns={[turn]} readOnly revisionSource={{ projectId: "child-project", sessionId: "child" }} renderActions={() => null}><AssistantThread {...assistantThreadFixtureProps({ projectId: "child-project", sessionId: "child", readOnly: true, events: [event], turns: [turn] })} /></DefinitionPlanWorkspace></ChatWorkspace>, { container: container! });
  await vi.waitFor(() => expect(container!.querySelector('.definition-plan-anchor button')).toBeTruthy());
  container.querySelector<HTMLButtonElement>('.definition-plan-anchor button')!.click();
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeTruthy());
  showRevisionDescription();
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("child original"));
  expect(document.querySelector("dialog")?.textContent).toContain("只供阅读");
  expect(document.querySelector("dialog")?.textContent).not.toContain("确认采纳");
  expect(calls).not.toContain("get_agent_interaction");
  document.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!.click();
  await renderReact(<ChatWorkspace sessionViews={["definition-plan"]} embedded scope="global" changeContext={null} title="project" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive"><DefinitionPlanWorkspace identity="project" locale="zh-CN" renderActions={() => null}><AssistantThread {...assistantThreadFixtureProps({ projectId: "child-project", sessionId: "child", events: [], turns: [] })} /></DefinitionPlanWorkspace></ChatWorkspace>, { container: container! });
  await vi.waitFor(() => expect(container!.querySelector('[data-interaction-id="child-revision"]')).toBeTruthy());
  showRevisionDescription(container);
  await vi.waitFor(() => expect(container!.textContent).toContain("child original"));
});

test("historical anchor stays readable when the action area omits the plan view", async () => {
  const item: AgentInteractionRequest = { requestId: "orphan-revision", projectId: "orphan-project", sessionId: "orphan", turnId: "orphan-turn", sourceAnchor: { assistantEventId: "orphan-event", afterPartId: "orphan-tool" }, revision: 0, processed: false, presentation: "blocker", payload: { kind: "definitionRevision", arguments: { proposalRevision: 1, proposalFingerprint: "p", submissionFingerprint: "f" } }, definitionProposal: { description: "orphan revision body", actionable: true, unavailableReason: null } };
  mockIPC(async (command, args) => { if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: (args as {sessionId?: string}).sessionId ?? null, changeId: (args as {changeId?: string}).changeId ?? null, interactions: [item] }); if (command === "get_change_interactions" || command === "get_agent_interaction") return [item]; if (command === "get_agent_permission_attention") return []; if (command === "list_session_messages") return { messages: [], paused: false, error: null }; if (command === "get_projection_invalidation_revision") return 1; throw new Error(`Unexpected IPC: ${command}`); }, { shouldMockEvents: true });
  const event: SessionEvent = { eventId: "orphan-event", sequence: 1, kind: "assistantMessage", content: "", parts: [{ id: "orphan-tool", kind: "toolCall", text: "", toolName: "sdable_propose_definition_revision", arguments: "{}", argumentsTruncated: false, result: JSON.stringify({ status: "awaitingHumanConfirmation", interactionId: item.requestId, proposalRevision: 1 }), resultTruncated: false, actionExecutionId: null, status: "complete" }] };
  const turn = { id: "orphan-turn", sessionId: "orphan", eventId: event.eventId } as AgentTurn;
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<ChatWorkspace sessionViews={[]} embedded scope="global" changeContext={null} title="orphan" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive"><DefinitionPlanWorkspace identity="orphan" locale="zh-CN" revisionEvents={[event]} revisionTurns={[turn]} readOnly revisionSource={{ projectId: "orphan-project", sessionId: "orphan" }} renderActions={() => null}><AssistantThread {...assistantThreadFixtureProps({ projectId: "orphan-project", sessionId: "orphan", readOnly: true, events: [event], turns: [turn] })} /></DefinitionPlanWorkspace></ChatWorkspace>, { container: container! });
  await vi.waitFor(() => expect(container!.querySelector('.definition-plan-anchor button')).toBeTruthy());
  expect(container!.querySelector(".definition-plan-entry")).toBeNull();
  container.querySelector<HTMLButtonElement>('.definition-plan-anchor button')!.click();
  await vi.waitFor(() => expect(document.querySelector("dialog")).toBeTruthy());
  showRevisionDescription();
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("orphan revision body"));
  expect(document.querySelector("dialog")?.textContent).toContain("只供阅读");
});
