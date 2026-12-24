import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { useState } from "react";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { ProjectBoard } from "./ProjectBoard";
import { ChangeDetailWorkspace } from "./ChangeDetailWorkspace";
import { ProjectChatWorkspace } from "./ProjectChatWorkspace";
import type { ChangeListQuery } from "../../types/changeQuery";
import "../../styles/app.scss";

const hooks = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, owners: new Map<string, ReturnType<typeof createProjectStore>>() }));
vi.mock("../../state/project/changeQueries", () => ({ changeQueries: new Proxy({}, {
  get: (_target, key) => Reflect.get(hooks.cache!, key).bind(hooks.cache),
}) }));
vi.mock("../../state/project/useProjectStore", () => ({
  useProjectScope: (projectId: string | null) => hooks.owners.get(projectId ?? "P"),
  useProjectData: () => ({ loading: false, error: null }),
}));
let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact(); for (const project of hooks.owners.keys()) hooks.cache?.releaseProject(project); hooks.owners.clear();  });
const t = locales["zh-CN"];
const noop = () => {};
const fixed = { start: "2026-10-01T00:00", end: "2026-10-31T23:59" };
const another = { start: "2026-09-01T00:00", end: "2026-09-30T23:59" };
const frames = () => new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));

async function setup() {
  for (const id of ["P", "Q"]) hooks.owners.set(id, createProjectStore(id));
  const calls: { project: string; query: ChangeListQuery }[] = [];
  hooks.cache = new ChangeQueryRequests(async (project, query) => {
    calls.push({ project, query });
    return { items: query.stage === "Draft" ? Array.from({ length: 24 }, (_, index) => ({ ...changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } }),
      change: { ...changeFixture({ projectId: project, id: `draft-${index}`, title: `滚动卡片 ${index}`, stage: "Draft" }), hasDescription: true } })) : [],
      matchedCount: query.stage === "Draft" ? 24 : 0, totalCount: query.stage === "Draft" ? 24 : 0, nextCursor: null, version: "fixed-snapshot" };
  }, project => hooks.owners.get(project)!);
  const workspace = createWorkspaceStore();
  for (const id of ["P", "Q"]) { workspace.filterBoardTime(id, fixed); workspace.selectChange(id, "draft-8"); }
  function Harness() {
    const [projectId, setProject] = useState("P");
    const [loading, setLoading] = useState(false);
    const route = useWorkspaceValue(projectId, state => state.route.view);
    const selected = useWorkspaceValue(projectId, state => state.selectedChangeId);
    const back = (delayed = false) => { setLoading(delayed); workspace.selectView(projectId, "board"); };
    const detail = <ChangeDetailWorkspace changeId={selected!} stage="Draft" sections={[{ id: "definition", label: "定义", content: <p>固定内容</p> }]}
      labels={{ stageBook: "详情", sections: "详情内容" }} tabLabels={{ definition: "定义", requirements: "验收项", runtime: "运行", history: "记录" }}
      viewState={{ activeTab: "definition", scrollTop: 0 }} onViewStateChange={noop}
      summary={<><button onClick={() => back()}>详情返回</button><button onClick={() => back(true)}>延迟内容返回</button><button onClick={() => workspace.selectView(projectId, "chat")}>打开聊天</button></>} />;
    const chat = <ProjectChatWorkspace projectId={projectId} chatSurface={{ kind: "closed" }} selectedSession={null} changes={[]} t={t} locale="zh-CN" sending={false}
      archivingSessionId={null} content={<p>聊天内容</p>} onBack={() => back()} onOpenDiscussion={noop} onOpenDetail={noop} onOpenPreview={noop} onArchive={noop} />;
    return <><div><button data-load onClick={() => setLoading(false)}>内容就绪</button><button data-filter onClick={() => workspace.filterBoardTime(projectId, another)}>切换筛选</button><button data-project onClick={() => setProject(projectId === "P" ? "Q" : "P")}>切换项目</button></div>
      <ProjectBoard project={{ id: projectId, name: "Scroll", sourcePath: "/fixture", managementPath: "/fixture/.sdable", sdablePath: "/fixture/.sdable", gitStatus: "existing", available: true }}
        loadingChanges={loading} selectedChangeId={selected} changeStageLabel={stage => stage} onSelectChange={id => workspace.selectChange(projectId, id)} pendingChangeOperations={{}} isDraftRunnable={() => true} onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={() => workspace.selectView(projectId, "detail")}
        sessionDropChangeId={null} onCreateChange={noop} activeSessionSpace="changes" onOpenBehavior={noop} onCloseBehavior={noop}
        behaviorPanel={null} behaviorCount={null} behaviorHeaderActions={null} behaviorContent={null} chatRail={null} settingsOpen={false} onOpenSettings={noop} t={t}
        workspaceContent={route === "detail" ? detail : route === "chat" ? chat : undefined} />
    </>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "720px";

  await renderReact(<WorkspaceStoreContext.Provider value={workspace}><Harness /></WorkspaceStoreContext.Provider>, { container: container! });
  const canvas = () => container!.querySelector<HTMLDivElement>(".board-main__canvas")!;
  const click = (label: string) => flushSync(() => [...container!.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === label)!.click());
  const openDetail = () => flushSync(() => container!.querySelector<HTMLButtonElement>('.board-card-shell[data-session-drop-change-id="draft-8"] .board-card')!.click());
  const move = async (left: number, top: number) => {
    canvas().scrollLeft = left; canvas().scrollTop = top;
    await vi.waitFor(() => expect(workspace.read("P").boardScroll).toMatchObject({ left, top }));
  };
  await vi.waitFor(() => expect(canvas().querySelectorAll(".board-card")).toHaveLength(24));
  await frames();
  expect(canvas().scrollWidth).toBeGreaterThan(canvas().clientWidth + 180);
  expect(canvas().scrollHeight).toBeGreaterThan(canvas().clientHeight + 460);
  return { workspace, calls, canvas, click, openDetail, move };
}

test("固定范围往返真实详情和聊天恢复Board两个轴，保持选择与查询身份", async () => {
  const h = await setup();
  await h.move(180, 460);
  const queries = structuredClone(h.workspace.read("P").queryPositions);
  const selection = h.workspace.read("P").selectedChangeId;
  const order = [...h.canvas().querySelectorAll(".board-card__title")].map(node => node.textContent);
  h.openDetail();
  expect(container!.querySelector(".change-detail-panels")).not.toBeNull();
  expect(h.canvas()).toBeNull();
  h.click("详情返回");
  await vi.waitFor(() => { expect(h.canvas().scrollLeft).toBe(180); expect(h.canvas().scrollTop).toBe(460); });
  await vi.waitFor(() => expect(document.activeElement).toBe(h.canvas().querySelector('.board-card-shell[data-session-drop-change-id="draft-8"] .board-card')));
  expect(h.workspace.read("P").queryPositions).toEqual(queries);
  expect(h.workspace.read("P").selectedChangeId).toBe(selection);
  expect([...h.canvas().querySelectorAll(".board-card__title")].map(node => node.textContent)).toEqual(order);
  h.openDetail(); h.click("打开聊天");
  expect(container!.querySelector(".chat-workspace")).not.toBeNull();
  flushSync(() => container!.querySelector<HTMLButtonElement>(`button[aria-label="${t.backToBoard}"]`)!.click());
  await vi.waitFor(() => { expect(h.canvas().scrollLeft).toBe(180); expect(h.canvas().scrollTop).toBe(460); });
  await vi.waitFor(() => expect(document.activeElement).toBe(h.canvas().querySelector('.board-card-shell[data-session-drop-change-id="draft-8"] .board-card')));
  expect(h.workspace.read("P").queryPositions).toEqual(queries);
  expect(h.workspace.read("P").selectedChangeId).toBe(selection);
  console.info("Board固定范围详情/聊天返回", JSON.stringify({ left: h.canvas().scrollLeft, top: h.canvas().scrollTop, selected: selection, queryPositions: queries, calls: h.calls }));
});

test("内容尚未撑开时保留恢复目标，尺寸就绪后恢复，筛选和Project隔离", async () => {
  const h = await setup();
  await h.move(180, 460);
  h.openDetail(); h.click("延迟内容返回");
  await frames();
  expect(h.canvas().scrollTop).toBe(0);
  expect(h.workspace.read("P").boardScroll).toMatchObject({ left: 180, top: 460 });
  h.click("内容就绪");
  await vi.waitFor(() => { expect(h.canvas().scrollLeft).toBe(180); expect(h.canvas().scrollTop).toBe(460); });
  h.click("切换筛选");
  await vi.waitFor(() => { expect(h.canvas().scrollLeft).toBe(0); expect(h.canvas().scrollTop).toBe(0); });
  await vi.waitFor(() => expect(h.canvas().querySelectorAll(".board-card")).toHaveLength(24));
  await frames();
  await h.move(100, 220);
  h.click("切换项目");
  await vi.waitFor(() => { expect(h.canvas().scrollLeft).toBe(0); expect(h.canvas().scrollTop).toBe(0); });
  h.click("切换项目");
  await vi.waitFor(() => { expect(h.canvas().scrollLeft).toBe(100); expect(h.canvas().scrollTop).toBe(220); });
  console.info("Board尺寸延迟与身份隔离", JSON.stringify({ delayedTarget: { left: 180, top: 460 }, restoredProjectP: { left: h.canvas().scrollLeft, top: h.canvas().scrollTop }, filter: h.workspace.read("P").board.time }));
});
