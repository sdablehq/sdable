import { ProjectWork, emptyCatalog } from "./work";
import { visits } from "./recent";
import { useState } from "react";
import { afterEach, test, expect, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";
import { useExploration } from "./useExploration";
import type { DirectionIndex } from "./data";
import "../../styles/app.scss";

afterEach(async () => {
  await cleanup();
  clearMocks();
  localStorage.removeItem("sdable:work-visits:" + projectId);
});

const person = "Alex";
const projectId = "test-exploration";
const space = "space1";
const context: DirectionIndex = {
  spaces: [
    {
      id: space,
      title: "语音输入",
      owner: person,
      pinned: false,
      waiting: false,
      needsInput: false,
      archived: false,
      created: 1,
      lastHuman: 1,
      lastNote: null,
      running: false,
      sessions: 1,
      notes: 0,
      assignable: false,
    },
  ],
  profiles: [{ id: person, name: person, retired: false }],
  links: [{ space, session: "b", title: "独立会话", archived: false }],
};
function session(id: string) {
  return agentSessionFixture({
    id,
    projectId,
    adapter: "codex",
    status: "connected",
    trigger: "changesNewSession",
    sessionSpace: "changes",
    subject: null,
  });
}
function Shell() {
  const [id, setId] = useState("a");
  const [visible, setVisible] = useState(false);
  const [change, setChange] = useState<string | null>(null);
  const nav = useExploration(
    projectId,
    true,
    true,
    visible,
    visible ? null : session(id),
    () => {
      setVisible(true);
      setChange(null);
    },
    (next) => {
      setId(next);
      setVisible(false);
    },
    undefined,
    {
      current: change,
      open: (target) => {
        setChange(target.id);
        setVisible(false);
      },
    },
  );
  return (
    <ProjectWork.Provider value={nav.work}>
      <div style={{ height: 650, width: 720 }}>
        {visible ? (
          nav.body
        ) : (
          <>
            <h1>{change ?? id}</h1>
            {nav.action}
            {nav.back && (
              <button type="button" onClick={nav.back}>
                返回空间
              </button>
            )}
          </>
        )}
      </div>
    </ProjectWork.Provider>
  );
}
test("an agent can save without stealing focus, only the originating chat follows an explicit switch", async () => {
  const owner = createWorkspaceStore();
  owner.selectProject(projectId);
  const reads = vi.fn();
  const commands = vi.fn();
  mockIPC(
    (command, args) => {
      commands(command);
      if (command === "read_exploration") {
        reads();
        if (
          args &&
          "query" in args &&
          args.query &&
          typeof args.query === "object" &&
          "kind" in args.query &&
          args.query.kind === "space"
        ) {
          return {
            notes: [],
            consultations: [],
            changes: [{ id: "C", title: "保留草稿", stage: "Ready" }],
            sessions: [{ id: "b", title: "独立会话", source: "a", inherited: 1, archived: false, gap: false }],
          };
        }
        return context;
      }
      if (command === "get_project_related_projection") return { sessions: [{ session: session("b"), eventCount: 0 }] };
      throw new Error("unexpected command " + command);
    },
    { shouldMockEvents: true },
  );
  await render(
    <WorkspaceStoreContext.Provider value={owner}>
      <Shell />
    </WorkspaceStoreContext.Provider>,
  );
  await expect.poll(() => reads.mock.calls.length).toBeGreaterThan(0);
  const notice = { projectId, space, source: "a", agent: true, target: "b", focus: false };
  await emit("sdable-exploration-updated", notice);
  await expect.element(page.getByRole("button", { name: /已保存到空间.*语音输入/ })).toBeVisible();
  await expect.element(page.getByRole("heading", { name: "a", exact: true })).toBeVisible();
  await emit("sdable-exploration-updated", { ...notice, source: "other", focus: true });
  await expect.element(page.getByRole("heading", { name: "a", exact: true })).toBeVisible();
  await emit("sdable-exploration-updated", { ...notice, focus: true });
  await expect.element(page.getByRole("heading", { name: "公共记录" })).toBeVisible();
  await page.getByRole("button", { name: /独立会话/ }).click();
  await expect.element(page.getByRole("heading", { name: "b", exact: true })).toBeVisible();
  await page.getByRole("button", { name: "返回空间" }).click();
  await expect.element(page.getByRole("heading", { name: "语音输入" })).toBeVisible();
  await page.getByRole("tab", { name: "变更" }).click();
  await page.getByRole("button", { name: /保留草稿/ }).click();
  await expect.element(page.getByRole("heading", { name: "C" })).toBeVisible();
  await page.getByRole("button", { name: "返回空间" }).click();
  await expect.element(page.getByRole("tab", { name: "变更" })).toHaveAttribute("aria-selected", "true");
  expect(commands).not.toHaveBeenCalledWith("send_agent_message");
  expect(commands).not.toHaveBeenCalledWith("update_exploration");
});

test("a reopened chat finds its persisted experiment without a live notice or a second write", async () => {
  const owner = createWorkspaceStore();
  owner.selectProject(projectId);
  const trial = { id: "trial", title: "文案对照", revision: 1, space: "", finished: null, created: 9, source: "a", versions: [] };
  const commands = vi.fn();
  mockIPC((command, payload) => {
    commands(command);
    if (command !== "read_exploration") throw new Error("unexpected command " + command);
    if ((payload as { query: { kind: string } }).query.kind === "index") return context;
    return {
      ...emptyCatalog,
      experiments: [
        { ...trial, id: "unrelated", title: "其他会话", source: "b" },
        { ...trial, id: "closed", title: "历史版本", finished: 12 },
        trial,
      ],
    };
  }, { shouldMockEvents: true });
  await render(<WorkspaceStoreContext.Provider value={owner}><Shell /></WorkspaceStoreContext.Provider>);
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await expect.element(button("新建实验")).toBeVisible();
  await expect.element(button("保存到空间")).toBeVisible();
  await button("打开实验 · 文案对照").click();
  await expect.element(page.getByRole("heading", { name: trial.title })).toBeVisible();
  expect(commands).not.toHaveBeenCalledWith("update_exploration");
});

test("two independent experiments from a project chat open side by side without a Space or another write", async () => {
  const owner = createWorkspaceStore();
  owner.selectProject(projectId);
  const experiments = ["删除前确认", "删除后撤销"].map((title, i) => ({
    id: "experiment-" + i, title, revision: 2, space: "", finished: null, created: 9, source: "a", versions: [],
    workspace: { id: "experiment-" + i, title, revision: 1, source: "a", entry: "index.html", kind: "web", created: 10 },
  }));
  const reads = new Set<string>();
  const writes = vi.fn();
  mockIPC((command, payload) => {
    if (command !== "read_exploration") return writes(command);
    const { query } = payload as { query: { kind: string; experiment: string } };
    if (query.kind === "index") return context;
    if (query.kind === "catalog") return { ...emptyCatalog, experiments };
    if (query.kind === "workspace") {
      reads.add(query.experiment);
      return { files: [{ path: "index.html", content: "<button>" + query.experiment + "</button>" }], workspace: [] };
    }
    throw new Error("unexpected read " + query.kind);
  }, { shouldMockEvents: true });
  await render(<WorkspaceStoreContext.Provider value={owner}><Shell /></WorkspaceStoreContext.Provider>);
  await page.getByRole("button", { name: "打开实验 · 删除前确认" }).click();
  await page.getByLabelText("添加到工作面").selectOptions("工作区 · 删除后撤销");
  const frame = (title: string) => document.querySelector<HTMLIFrameElement>('iframe[title="' + title + '"]');
  await expect.poll(() => frame("删除后撤销")?.clientWidth).toBeGreaterThan(0);
  const first = frame("删除前确认")!.getBoundingClientRect();
  expect(first.width).toBeGreaterThan(0);
  expect(frame("删除后撤销")!.getBoundingClientRect().left).toBeGreaterThan(first.right);
  expect([...reads].sort()).toEqual(["experiment-0", "experiment-1"]);
  expect(writes).not.toHaveBeenCalled();
});

test("a conversation can start without a Space, link and unlink without cloning, and revisit by identity", async () => {
  const owner = createWorkspaceStore();
  owner.selectProject(projectId);
  const actions = vi.fn();
  const trial = {
    id: "trial",
    title: "录音状态",
    revision: 1,
    space: "",
    finished: null,
    created: 9,
    source: "a",
    versions: [],
  };
  let created = false;
  let linked = false;
  mockIPC(
    (command, payload) => {
      const args = payload as { query: { kind: string }; action: { kind: string; linked?: boolean } };
      if (command === "read_exploration") {
        if (args.query.kind === "index") return context;
        if (args.query.kind === "catalog")
          return {
            ...emptyCatalog,
            experiments: created ? [trial] : [],
            conversations: [
              { id: "a", title: "原始讨论", space: null, dispatchOrigin: null, running: false, pending: false },
            ],
            experimentSpaces: linked ? [{ experiment: "trial", space }] : [],
          };
      }
      if (command === "update_exploration") {
        actions(args);
        if (args.action.kind === "startExperiment") {
          created = true;
          return trial.id;
        }
        if (args.action.kind === "setRelation") {
          linked = !!args.action.linked;
          return "receipt";
        }
      }
      throw new Error("unexpected command " + command);
    },
    { shouldMockEvents: true },
  );
  await render(
    <WorkspaceStoreContext.Provider value={owner}>
      <Shell />
    </WorkspaceStoreContext.Provider>,
  );
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button("新建实验").click();
  await page.getByRole("textbox", { name: "实验名称" }).fill(trial.title);
  await page.getByRole("dialog").getByRole("button", { name: "新建实验" }).click();
  await expect.element(page.getByRole("heading", { name: trial.title })).toBeVisible();
  expect(actions.mock.calls[0]?.[0]).toMatchObject({
    sessionId: "a",
    action: { kind: "startExperiment", space: "", title: trial.title },
  });
  await button("关联").click();
  await button("关联 语音输入").click();
  await button("解除关联 语音输入").click();
  await expect.element(button("关联 语音输入")).toBeEnabled();
  expect(actions.mock.calls.slice(1).map(([arg]) => arg.action)).toEqual(
    [true, false].map((value) => ({
      kind: "setRelation",
      space,
      experiment: trial.id,
      linked: value,
    })),
  );
  expect(visits(projectId).map(({ kind, id }) => [kind, id])).toEqual([
    ["experiment", "trial"],
    ["conversation", "a"],
  ]);
  expect(visits("unrelated-project")).toEqual([]);
  await expect.element(page.getByRole("heading", { name: trial.title })).toBeVisible();
});
