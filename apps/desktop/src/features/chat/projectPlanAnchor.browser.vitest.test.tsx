import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import type { DefinitionPlanRecord, SessionEvent } from "../../types/session";
import { AssistantThread } from "./AssistantThread";
import { ChatWorkspace } from "./ChatWorkspace";
import { DefinitionPlanWorkspace } from "./DefinitionPlanWorkspace";
import { planRecord } from "./definitionPlanTestFixtures";

afterEach(async () => { await cleanup(); clearMocks(); });

test("late Project Plan anchors open their own versions at the original tool parts", async () => {
  mockIPC(async (command) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: "s", changeId: null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(command);
  }, { shouldMockEvents: true });

  const event: SessionEvent = {
    eventId: "assistant", sequence: 1, kind: "assistantMessage", content: "",
    parts: ["A", "B"].map(id => ({
      id, kind: "toolCall", text: "", toolName: "sdable_create_definition_plan",
      arguments: "{}", argumentsTruncated: false, result: "{}", resultTruncated: false,
      actionExecutionId: null, status: "complete",
    })),
  };
  const record = (id: string, part?: string) => planRecord(id, "version-" + id, {
    review: { version: 1, locale: "zh-CN", title: "方案 " + id, description: id + " 正文",
      documents: { proposal: id, design: id, tasks: id, specs: [] } },
    sourceAnchor: part ? { assistantEventId: event.eventId, afterPartId: part } : null,
  });
  const thread = assistantThreadFixtureProps({ projectId: "p", sessionId: "s", events: [event] });
  const view = (records: DefinitionPlanRecord[]) =>
    <ChatWorkspace embedded sessionViews={["definition-plan"]} scope="global" changeContext={null}
      title="会话" chatLabel="会话" backNavigation={null} viewTabs={null} lifecycle="established"
      archiveDisabled={false} archiveLabel="归档">
      <DefinitionPlanWorkspace records={records} identity="s" locale="zh-CN" renderActions={() => null}>
        <AssistantThread {...thread} />
      </DefinitionPlanWorkspace>
    </ChatWorkspace>;
  const { rerender, container } = await render(view([record("B", "missing"), record("A")]));
  const pills = () => [...container.querySelectorAll<HTMLElement>("[data-proposal-reference]")];
  expect(pills()).toHaveLength(0);
  await rerender(view([record("B", "B"), record("A")]));
  await vi.waitFor(() => expect(pills().map(pill => pill.dataset.proposalReference)).toEqual(["version-B"]));
  await rerender(view([record("B", "B"), record("A", "A")]));
  await vi.waitFor(() => expect(pills().map(pill => pill.dataset.proposalReference)).toEqual(["version-A", "version-B"]));
  for (const [index, id] of ["A", "B"].entries()) {
    pills()[index]!.querySelector("button")!.click();
    await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain(id + " 正文"));
    document.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!.click();
    await vi.waitFor(() => expect(document.querySelector("dialog")).toBeNull());
  }
});

test("冷进入显示唯一工具位置和创建回执，关闭后生成取消与晚到的来源各自更新", async () => {
  mockIPC(async command => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: "s", changeId: null });
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(command);
  }, { shouldMockEvents: true });
  const event: SessionEvent = {
    eventId: "assistant", sequence: 1, kind: "assistantMessage", content: "",
    parts: ["unique", "ambiguous", "ambiguous"].map(id => ({
      id, kind: "toolCall", text: "", toolName: "sdable_create_definition_plan", arguments: "{}",
      argumentsTruncated: false, result: "{}", resultTruncated: false, actionExecutionId: null, status: "complete",
    })),
  };
  const thread = assistantThreadFixtureProps({ projectId: "p", sessionId: "s", events: [event] });
  const release = vi.fn();
  const retain = vi.fn(() => release);
  const record = planRecord("own", "v", { versionSequence: 2, review: { version: 1, locale: "zh-CN", title: "唯一来源",
    description: "仅在面板读取的正文", documents: { proposal: "p", design: "d", tasks: "t", specs: [] } } });
  const view = (part: string, complete: boolean, records: DefinitionPlanRecord[]) => <ChatWorkspace embedded scope="global"
    sessionViews={["definition-plan"]} changeContext={null} title="会话" chatLabel="会话" backNavigation={null} viewTabs={null}
    lifecycle="established" archiveDisabled={false} archiveLabel="归档" projectPlanEntry={{ available: true, complete, latestVersions: { own: 2 },
      retry: () => {}, anchors: [{ planId: "own", proposalEventId: "v", title: "唯一来源", confirmed: true,
        sourceAnchor: { assistantEventId: "assistant", afterPartId: part } }] }}>
    <DefinitionPlanWorkspace identity="s" locale="zh-CN" renderActions={() => null} records={records} retainMaterials={retain}>
      <AssistantThread {...thread} />
    </DefinitionPlanWorkspace>
  </ChatWorkspace>;
  const { container, rerender } = await render(view("ambiguous", true, []));
  const anchors = () => container.querySelectorAll<HTMLButtonElement>('[data-proposal-reference] button');
  const check = () => container.querySelector(".definition-plan-entry__done");
  expect(anchors()).toHaveLength(0);
  expect(check()).toBeTruthy();
  const old = planRecord("own", "old", { versionSequence: 1, review: { ...record.review!, description: "不应显示的旧正文" } });
  await rerender(view("unique", true, [old]));
  await vi.waitFor(() => expect(anchors()).toHaveLength(1));
  expect(anchors()[0]?.title).toContain("唯一来源");
  expect(retain).not.toHaveBeenCalled();
  anchors()[0]!.click();
  await vi.waitFor(() => expect(retain).toHaveBeenCalledTimes(1));
  expect(document.querySelector("dialog")?.textContent).not.toContain("不应显示的旧正文");
  await rerender(view("unique", true, [planRecord("other", "v-other"), record]));
  await vi.waitFor(() => expect(document.querySelector("dialog")?.textContent).toContain("仅在面板读取的正文"));
  document.querySelector<HTMLButtonElement>('[aria-label="关闭"]')!.click();
  await vi.waitFor(() => expect(release).toHaveBeenCalledTimes(1));
  await rerender(view("missing", false, [record]));
  expect(anchors()).toHaveLength(0);
  expect(check()).toBeNull();
  await rerender(view("unique", true, [record]));
  expect(check()).toBeTruthy();
  expect(anchors()).toHaveLength(1);
  expect(retain).toHaveBeenCalledTimes(1);
});
