import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { useExploration } from "../exploration/useExploration";
import type { ExplorationProps } from "../exploration/ExplorationPage";
import type { DirectionIndex, Experiment, Version } from "../exploration/data";
import { harness } from "./useProjectEntrySessionActions.fixtures.test";
import "../../styles/app.scss";

const projectId = "project";
const sessionId = "linked";
const index: DirectionIndex = {
  spaces: [
    {
      id: "s",
      title: "阅读体验",
      owner: "alex",
      pinned: true,
      archived: false,
      created: 1,
      lastHuman: 1,
      lastNote: null,
      waiting: false,
      assignable: false,
      running: false,
      needsInput: false,
      notes: 0,
      sessions: 1,
    },
  ],
  links: [{ session: sessionId, space: "s", title: "原始讨论", archived: false }],
  profiles: [{ id: "alex", name: "Alex", retired: false }],
};
const session = agentSessionFixture({
  id: sessionId,
  projectId,
  status: "connected",
  parentSessionId: null,
  subject: null,
  sessionSpace: "changes",
  trigger: "changesNewSession",
  adapter: "codex",
  model: "selected",
  reasoningEffort: "high",
  serviceTier: null,
});
const base: Version = {
  id: "v1",
  artifact: "a",
  kind: "web",
  title: "试读",
  number: 1,
  entry: "index.html",
  source: null,
  created: 8,
  retained: false,
  final: false,
  available: true,
};

function Surface({ sendEdit, select, visible }: {
  sendEdit: ExplorationProps["sendEdit"]; select: (id: string) => void; visible: boolean;
}) {
  const nav = useExploration(projectId, true, true, visible, null, () => {}, select, undefined, undefined, sendEdit);
  return <div style={{ width: 950, height: 620 }}>{visible && nav.body}</div>;
}
const button = (name: string | RegExp) => page.getByRole("button", { name });

test.each(["fresh", "conversation"] as const)(
  "a %s edit uses the shared queue and refreshes the workspace in place",
  async (mode) => {
    const targetId = mode === "fresh" ? "dispatch" : sessionId;
    const h = harness();
    h.workspace.editComposerPermission(projectId, sessionId, "requestApproval");
    const select = vi.fn();
    const enqueue = vi.fn();
    let started = false;
    const experiment: Experiment = {
      id: "try",
      space: "s",
      title: "段落布局",
      source: null,
      created: 5,
      finished: null,
      revision: 2,
      workspace: {
        id: "try",
        source: null,
        kind: "web",
        entry: base.entry,
        title: base.title,
        revision: 2,
        created: 8,
      },
      versions: [],
    };
    const reads = vi.fn();
    mockIPC(
      (command, args) => {
        const data = args as { query?: { kind: string }; sessionId?: string };
        if (command === "read_exploration") {
          if (data.query?.kind === "index") return index;
          if (data.query?.kind === "space")
            return {
              sessions: [{ ...session, archived: false }],
              notes: [],
              consultations: [],
              experiments: [experiment],
            };
          if (data.query?.kind === "workspace")
            return {
              files: [{ path: base.entry, content: "<button style='width:100vw;height:100vh'>试读</button>" }],
              workspace: [],
            };
        }
        if (command === "list_agent_sessions") {
          reads(args);
          return [session];
        }
        if (command === "list_agent_turns" && data.sessionId === targetId)
          return started ? [{ id: enqueue.mock.calls[0]![0].turnId, phase: "streaming" }] : [];
        if (command === "list_session_messages" && data.sessionId === targetId)
          return { messages: [{ turnId: enqueue.mock.calls[0]![0].turnId, state: "pending" }] };
        if (mode === "conversation" && command === "enqueue_session_message") {
          enqueue(args);
          return { outcome: "queued" };
        }
        if (mode === "fresh" && command === "start_and_send_agent_message") {
          enqueue(args);
          return { session: { ...session, id: targetId, status: "disconnected" }, eventCount: 1 };
        }
        throw Error("Unexpected command " + command);
      },
      { shouldMockEvents: true },
    );
    const actions = await h.render();
    const surface = (visible: boolean) => (
      <WorkspaceStoreContext.Provider value={h.workspace}>
        <Surface sendEdit={actions.submitExplorationMessage} select={select} visible={visible} />
      </WorkspaceStoreContext.Provider>
    );
    const view = await render(surface(true));
    await button(/阅读体验/).click();
    await button(/段落布局/).click();
    await button("沉浸模式").click();
    await button("标记画面").click();
    await page.getByRole("group", { name: "圈选画面" }).click();
    await page.getByLabelText("标记说明").fill("把按钮改小");
    await button("保存批注").click();
    expect(enqueue).not.toHaveBeenCalled();
    if (mode === "fresh") await button(/^发送$/).click();
    else {
      await button("其他发送方式").click();
      await page.getByRole("menuitem", { name: /让 Alex 处理/ }).click();
    }
    await expect.element(page.getByText("已发送 · 查看会话")).toBeVisible();
    expect(enqueue).toHaveBeenCalledTimes(1);
    expect(h.projectScope.canRelease()).toBe(true);
    expect(reads).toHaveBeenCalledExactlyOnceWith({ projectId, sessionId });
    const input = {
      model: "selected",
      reasoningEffort: "high",
      permissionMode: "requestApproval",
      content: "把按钮改小",
    };
    expect(enqueue).toHaveBeenCalledWith(
      expect.objectContaining({ structured: expect.objectContaining({ text: "", blocks: [expect.objectContaining({ mode: "edit", type: "annotation" })] }), ...(mode === "fresh" ? {
        projectId, ...input, adapter: "codex", trigger: "changesNewSession",
        turnId: expect.stringMatching(/^turn:annotation-/),
        placement: { kind: "exploration", source: sessionId, space: "s", title: "批注修改 · 段落布局" },
      } : {
        sessionId: targetId, turnId: expect.stringMatching(/^turn:/), input: expect.objectContaining(input),
      }) }),
    );
    await button("退出沉浸").click();
    await view.rerender(surface(false));
    started = true;
    await emit("sdable-agent-turn-started", { sessionId: targetId, streamSessionId: targetId });
    await expect.poll(() => h.workspace.read(projectId).preview.requests.try?.phase).toBe("running");
    await view.rerender(surface(true));
    await button(/段落布局/).click();
    await button("沉浸模式").click();
    await expect.element(page.getByText("正在修改 · 查看会话")).toBeVisible();
    await expect.element(button("标记画面")).toBeDisabled();
    expect(enqueue).toHaveBeenCalledTimes(1);
    await emit("sdable-agent-turn-finished", { sessionId: "another", streamSessionId: "another" });
    await expect.element(page.getByText("正在修改 · 查看会话")).toBeVisible();
    experiment.workspace = { ...experiment.workspace!, revision: 3, source: targetId };
    experiment.revision++;
    await emit("sdable-exploration-updated", { projectId, space: "s", source: targetId, agent: true, focus: false });
    await expect.element(page.getByText("工作区已更新")).toBeVisible();
    expect(document.querySelector("dialog:modal")).not.toBeNull();
    expect(experiment.versions).toHaveLength(0);
    expect(select).not.toHaveBeenCalled();
    await button("退出沉浸").click();
  },
);

test("an archived or unrelated session cannot receive preview instructions", async () => {
  const h = harness();
  const send = vi.fn();
  let target = session;
  mockIPC((command) => {
    if (command === "list_agent_sessions") return [target];
    send(command);
    return { outcome: "queued" };
  });
  const actions = await h.render();
  for (const overrides of [
    { status: "archived" as const },
    { id: "other" },
    { projectId: "other" },
    { subject: { kind: "change" as const, changeId: "C" } },
  ]) {
    target = { ...session, ...overrides };
    expect(
      (
        await actions.submitExplorationMessage(sessionId, "test", {
          kind: "fresh",
          space: "s",
          title: "test",
          request: "abc",
        })
      ).kind,
    ).toBe("admission-failed");
  }
  expect(send).not.toHaveBeenCalled();
});

test("a fresh edit never falls back to the source when the requested sibling is invalid", async () => {
  const h = harness();
  h.workspace.editComposerPermission(projectId, sessionId, "requestApproval");
  const queue = vi.fn();
  const write = vi.fn();
  mockIPC((command, args) => {
    if (command === "list_agent_sessions") return [session];
    if (command === "start_and_send_agent_message") {
      write(args);
      return { session, eventCount: 1 };
    }
    queue(command);
    return { outcome: "queued" };
  });
  const actions = await h.render();
  const result = await actions.submitExplorationMessage(sessionId, "edit", {
    kind: "fresh",
    space: "s",
    title: "edit",
    request: "retry",
  });
  expect(result.kind).toBe("admission-failed");
  expect(write).toHaveBeenCalledTimes(1);
  expect(queue).not.toHaveBeenCalled();
});

test("retry after a lost first-message receipt keeps the original command identity", async () => {
  const h = harness();
  h.workspace.editComposerPermission(projectId, sessionId, "requestApproval");
  const attempts: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "list_agent_sessions") return [session];
    if (command !== "start_and_send_agent_message") throw Error(command);
    attempts.push(args);
    if (attempts.length === 1) throw Error("lost receipt");
    return { session: { ...session, id: "recovered" }, eventCount: 1 };
  });
  const actions = await h.render();
  const send = () => actions.submitExplorationMessage(sessionId, "resize", {
    kind: "fresh", space: "s", title: "edit", request: "annotation-stable",
  });
  expect((await send()).kind).toBe("unconfirmed");
  expect(await send()).toMatchObject({ kind: "accepted", sessionId: "recovered" });
  expect(attempts).toHaveLength(2);
  expect(attempts[0]).toEqual(attempts[1]);
  expect(h.projectScope.canRelease()).toBe(true);
});
