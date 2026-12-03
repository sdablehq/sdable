import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { afterEach, expect, test } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { createProjectStore } from "../../state/project/projectStore";
import type { AgentEventPage, SessionEvent } from "../../types/session";
import { useAgentHistory } from "../projects/useAgentHistory";
import { AssistantThread } from "./AssistantThread";
import "../../styles/app.scss";
import "../../styles/appearance.scss";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

test("冷读缺少可信 Steering 切点时保留正文并说明位置未确认，可信回放恢复后原诊断消失", async () => {
  const projectId = "steering-history-diagnostic";
  const sessionId = "cold-steering";
  const projectScope = createProjectStore(projectId);
  const session = agentSessionFixture({ id: sessionId, projectId, adapter: "codex", status: "connected",
    providerSessionId: "provider", providerWorkspace: "/workspace", sessionSpace: "principles" });
  const cut = { userEventId: "user:followup", assistantEventId: "assistant:owner",
    parts: [{ partId: "reply", textOffsetUtf16: "此前😀".length }] };
  const messages: SessionEvent[] = [
    { eventId: "user:owner", sequence: 0, kind: "userMessage", content: "普通起始输入", parts: [], inputPositionUnverified: true },
    { eventId: "assistant:owner", sequence: 1, kind: "assistantMessage", content: "此前😀随后", parts: [{
      id: "reply", kind: "text", text: "此前😀随后", status: "complete", toolName: null, arguments: null,
      argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null,
    }] },
    { eventId: cut.userEventId, sequence: 2, kind: "userMessage", content: "调整方向", parts: [], steeringBoundary: cut },
  ];
  const initial: AgentEventPage = { messages, messageRevisions: {}, historySnapshotGeneration: 1, beforeCursor: null, hasMore: false,
    history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [],
    definitionSaveResults: [], unverifiedInputPositionIds: [cut.userEventId] };
  let currentPage = initial;
  mockIPC(command => {
    if (command === "list_agent_events") return currentPage;
    if (command === "get_projection_invalidation_revision") return 0;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });

  function Reader() {
    const history = useAgentHistory({ projectScope, session, enabled: true, refreshKey: "cold",
      visibleSessionId: () => sessionId, onGovernanceRead: async () => {} });
    return <>
      <button type="button" onClick={history.retry}>重新读取历史</button>
      <AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId, events: history.events, readOnly: true })}
        interactionActive={false} locale="zh-CN" />
    </>;
  }

  const container = document.createElement("div");
  container.style.height = "400px";
  document.body.append(container);
  await render(<Reader />, { container });
  const input = page.getByText("调整方向", { exact: true });
  const unsplit = page.getByText("此前😀随后", { exact: true });
  const diagnostic = page.getByText("输入位置未确认", { exact: true });
  await expect.element(page.getByText("普通起始输入", { exact: true })).toBeVisible();
  await expect.element(input).toBeVisible();
  await expect.element(unsplit).toBeVisible();
  await expect.element(diagnostic).toBeVisible();
  expect(unsplit.element().compareDocumentPosition(input.element()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(diagnostic.element().closest("[data-reading-message]")?.getAttribute("data-reading-message")).toBe(cut.userEventId);
  expect(input.elements()).toHaveLength(1);

  currentPage = { ...initial, historySnapshotGeneration: 2, steeringBoundaries: [cut], unverifiedInputPositionIds: [] };
  await page.getByRole("button", { name: "重新读取历史" }).click();
  await expect.element(page.getByText("随后", { exact: true })).toBeVisible();
  await expect.element(diagnostic).not.toBeInTheDocument();
  const prefix = page.getByText("此前😀", { exact: true }).element();
  const suffix = page.getByText("随后", { exact: true }).element();
  expect(prefix.compareDocumentPosition(input.element()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(input.element().compareDocumentPosition(suffix) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(input.elements()).toHaveLength(1);
});
