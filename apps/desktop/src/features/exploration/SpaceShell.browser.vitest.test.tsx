import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { applicationStore } from "../../state/application/applicationStore";
import { locales } from "../../i18n/locales";
import { ProjectDesk } from "../projects/ProjectDesk";
import { SessionRail } from "../projects/SessionRail";
import { WorkPage } from "./WorkPage";
import { emptyCatalog, type Work, type WorkTarget } from "./work";
import { NewSessionButton } from "../projects/ProjectSessionRail";
import "./work.scss";
import { ExplorationPage } from "./ExplorationPage";
import type { Detail, Space } from "./data";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import "./exploration.scss";

const initialLocale = applicationStore.getState().locale;
afterEach(async () => {
  await cleanup();
  clearMocks();
  document.documentElement.style.removeProperty("--appearance-ui-size");
  applicationStore.setState({ locale: initialLocale });
});
const noop = () => {};
const t = locales["zh-CN"];
const base = new Date(2026, 11, 16, 14, 20).getTime();
const min = 60_000;
const space: Space = {
  id: "speech",
  title: "语音输入",
  owner: "p",
  created: base,
  archived: false,
  pinned: true,
  waiting: false,
  assignable: false,
  lastHuman: base,
  lastNote: base,
  running: false,
  needsInput: false,
  sessions: 4,
  notes: 3,
};
const profile = { id: "p", name: "Nova", retired: false };
const session = { source: null, inherited: 0, gap: false, archived: false };
const note = { source: null, category: "idea" as const, replaces: null, supersededBy: null, cited: false };
const experiment = { space: space.id, finished: null, source: "a", versions: [], revision: 1 };
const detail: Detail & Required<Pick<Detail, "experiments">> = {
  sessions: [
    { ...session, id: "a", title: "怎样让听写随时可用" },
    { ...session, id: "b", title: "中英文混说与项目词汇", source: "a", inherited: 36 },
    { ...session, id: "c", title: "离线模型选型" },
    { ...session, id: "d", title: "修正录音波形", dispatchOrigin: "a", attached: base + 48 * min },
  ],
  notes: [
    {
      ...note,
      id: "n3",
      created: base + 59 * min,
      proposer: "human",
      recorder: "human",
      text: "听写完先回到输入框，我想自己决定什么时候发出去。",
    },
    {
      ...note,
      id: "n2",
      created: base + 29 * min,
      proposer: "p",
      recorder: "p",
      text: "切换应用时，录音可以保留在本地。回到窗口后接着说。",
    },
    { ...note, id: "n1", created: base, proposer: "human", recorder: "human", text: "想在圈选之后直接说出修改意见。" },
  ],
  experiments: [
    {
      ...experiment,
      id: "one",
      title: "按住空格说话",
      created: base + 8 * min,
      workspace: {
        id: "one",
        source: "a",
        title: "录音与实时反馈",
        kind: "web",
        entry: "index.html",
        created: base + 9 * min,
        revision: 1,
      },
    },
    {
      ...experiment,
      id: "two",
      title: "中英文混说",
      created: base + 34 * min,
      workspace: {
        id: "two",
        source: "b",
        title: "项目词汇对照记录",
        kind: "document",
        entry: "notes.md",
        created: base + 41 * min,
        revision: 1,
      },
    },
    { ...experiment, id: "three", title: "离线听写", created: base + 45 * min },
    { ...experiment, id: "four", title: "全双工语音", created: base - 45 * min, finished: base - 20 * min },
  ],
  consultations: [],
};
const chat = vi.fn(async () => {});
function Shell({ projectName = "山岚笔记" }: { projectName?: string }) {
  const [current, go] = useState<WorkTarget>({ shelf: "sky", space: space.id });
  const open = current.space ?? null;
  const show = (next: string | null) => go(next ? { shelf: "sky", space: next } : { shelf: "sky" });
  const work: Work = {
    current,
    go,
    zh: true,
    project: "P",
    loading: false,
    error: false,
    retry: noop,
    recent: [],
    index: { spaces: [space], profiles: [profile], links: [] },
    catalog: {
      ...emptyCatalog,
      experiments: detail.experiments,
      experimentSpaces: detail.experiments.map((x) => ({ experiment: x.id, space: space.id })),
    },
    open: (kind, id) => {
      if (kind === "experiment") go({ shelf: "trials", experiment: id });
    },
    save: vi.fn(),
  };
  return (
    <div className="app-shell--macos-titlebar">
      <ProjectDesk
        project={{
          id: "P",
          name: projectName,
          sourcePath: "/fixture",
          managementPath: "/fixture/.sdable",
          sdablePath: "/fixture/.sdable",
          gitStatus: "existing",
          available: true,
        }}
        loadingChanges={false}
        selectedChangeId={null}
        changeStageLabel={(stage) => stage}
        onSelectChange={noop}
        pendingChangeOperations={{}}
        isDraftRunnable={() => true}
        onAdvanceDraft={noop}
        onWorkRoundPlayback={async () => {}}
        onPrepareAccept={noop}
        onOpenChange={noop}
        sessionDropChangeId={null}
        onCreateChange={noop}
        activeSessionSpace="changes"
        onOpenBehavior={noop}
        onOpenChangeList={noop}
        behaviorPanel={null}
        behaviorCount={null}
        behaviorHeaderActions={null}
        behaviorContent={null}
        settingsOpen={false}
        onOpenSettings={noop}
        locale="zh-CN"
        t={t}
        work={work}
        newConversation={
          <NewSessionButton primary t={t} trigger="changesNewSession" pointer={false} onClick={noop}
            agentConfigurationRequired={false} onConfigureAgent={noop} intentReady={() => true}
            startNewSessionPointer={noop} moveNewSessionPointer={noop}
            finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
        }
        exploring
        inSpace={!!open}
        chatRail={
          <SessionRail space="changes" label={t.discussion} newSessionControl={<button>{t.newSession}</button>}>
            <div>{t.projectSession}</div>
          </SessionRail>
        }
        workspaceContent={
          current.experiment || current.shelf === "trials" || current.shelf === "artifacts" || current.shelf === "recent" ? (
            <WorkPage work={work} chat={chat} sendEdit={vi.fn()} />
          ) : (
            <ExplorationPage
              project="P"
              index={{ spaces: [space], profiles: [profile], links: [] }}
              zh
              open={open}
              show={show}
              chat={chat}
              pending={false}
              error={false}
              retry={noop}
              save={vi.fn()}
              revision={1}
              sendEdit={vi.fn()}
            />
          )
        }
      />
    </div>
  );
}
async function capture(name: string) {
  if (!import.meta.env.VITE_CAPTURE_EXPLORATION) return;
  await page.getByRole("heading", { name: "语音输入" }).hover();
  await new Promise((resolve) => setTimeout(resolve, 600));
  await page.screenshot({ path: "../../../../../.test-results/desk-" + name + ".png" });
}

test("new conversation stays visible on the space, experiments and preview while only secondary navigation collapses", async () => {
  await page.viewport(1440, 850);
  applicationStore.setState({ locale: "zh-CN" });
  mockIPC(
    (command, args) => {
      if (command === "read_exploration")
        return (args as { query: { kind: string } }).query.kind === "space"
          ? detail
          : { files: [{ path: "index.html", content: "<input>" }], workspace: [] };
      if (command === "get_orchestration")
        return {
          snapshot: {
            configuration: { projectId: "P", revision: 0, workLimit: 2, blockedLimit: 2, authorization: null },
            tasks: [],
            requests: [],
            markers: [],
            backpressure: false,
            humanStartCount: 0,
          },
          paused: true,
          failure: null,
          merged: [],
        };
      return 0;
    },
    { shouldMockEvents: true },
  );
  const { __TAURI_INTERNALS__: host } = window as unknown as {
    __TAURI_INTERNALS__: { invoke: (command: string, args?: { event?: string; payload?: number[] }) => Promise<unknown> };
  };
  const invoke = vi.spyOn(host, "invoke");
  const brandSize = () => invoke.mock.calls.findLast(
    ([command, args]) => command === "plugin:event|emit_to" && args?.event === "sdable-project-brand",
  )?.[1]?.payload;
  const store = createWorkspaceStore();
  store.selectProject("P");
  const shell = (name = "山岚笔记") => (
    <WorkspaceStoreContext.Provider value={store}>
      <Shell projectName={name} />
    </WorkspaceStoreContext.Provider>
  );
  const longName = "山岚笔记 · macOS-desktop-experiment-workspace";
  const view = await render(shell(longName));
  const button = (name: string | RegExp) => page.getByRole("button", { name, exact: typeof name === "string" });
  await expect.element(page.getByText("公共记录")).toBeVisible();
  const left = button("收起侧栏").element();
  const right = document.querySelector<HTMLButtonElement>("[data-conversations-trigger]")!;
  const rail = document.querySelector<HTMLElement>(".desk-rail")!;
  const togglePosition = left.getBoundingClientRect();
  const navRect = document.querySelector(".project-navigation")!.getBoundingClientRect();
  const gripEdge = () => left.querySelector("svg")!.getBoundingClientRect().left;
  expect(gripEdge()).toBeCloseTo(navRect.right, 0);
  expect(togglePosition.y + togglePosition.height / 2).toBeCloseTo(navRect.y + navRect.height / 2, 0);
  await expect.element(button(t.newSession)).toBeVisible();
  await expect.element(button(/修正录音波形/)).toBeVisible();
  const mark = document.querySelector<HTMLElement>(".desk-identity")!;
  const brand = mark.closest(".desk-brand")!;
  const entry = button(t.newSession).element();
  const iconPositions = () => [mark.querySelector("img")!, entry.querySelector("svg")!].map(icon => {
    const { x, y } = icon.getBoundingClientRect();
    return { x, y };
  });
  const expandedIcons = iconPositions();
  expect(getComputedStyle(entry).backgroundColor).toBe(getComputedStyle(brand).backgroundColor);
  expect(getComputedStyle(entry.querySelector("svg")!).backgroundColor).toBe("rgba(0, 0, 0, 0)");
  expect(entry.getBoundingClientRect().height).toBe(40);
  await expect.poll(brandSize).toEqual([mark.offsetWidth, mark.offsetHeight]);
  const project = button(longName);
  const label = project.element().querySelector("span")!;
  expect(label.scrollWidth).toBeGreaterThan(label.clientWidth);
  expect(project.element().getBoundingClientRect().left).toBeGreaterThanOrEqual(
    mark.getBoundingClientRect().right,
  );
  await project.click();
  await expect.element(page.getByRole("dialog", { name: t.projectInfo }).getByText(longName)).toBeVisible();
  await capture("project-long");
  await project.click();
  await view.rerender(shell());
  await capture("space-window");
  if (import.meta.env.VITE_CAPTURE_EXPLORATION) {
    await page.elementLocator(left).hover();
    await Promise.all(left.getAnimations({ subtree: true }).map(a => a.finished.catch(noop)));
    await page.screenshot({ path: "../../../../../.test-results/desk-grip-hover.png" });
  }
  const navigation = document.querySelector<HTMLElement>(".project-navigation")!;
  const glow = () => getComputedStyle(navigation, "::before");
  const showLights = async (name: string) => {
    await emit("sdable-brand-controls-visible", true);
    await expect.poll(() => glow().opacity).toBe("1");
    expect(glow().backgroundImage).toContain("radial-gradient");
    expect(parseFloat(glow().height)).toBeLessThan(mark.offsetHeight);
    expect(glow().pointerEvents).toBe("none");
    await capture(name);
    await emit("sdable-brand-controls-visible", false);
    await expect.poll(() => getComputedStyle(mark).opacity).toBe("1");
  };
  await showLights("brand-lights");
  await button(/修正录音波形/).click();
  expect(chat).toHaveBeenCalledWith("d");
  await button(/按住空格说话/).click();
  await expect.element(button("沉浸模式")).toBeVisible();
  const frame = document.querySelector("iframe")!;
  const original = frame.contentWindow;
  const hit = (element: Element) => {
    const rect = element.getBoundingClientRect();
    return element.contains(document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2));
  };
  expect(hit(left) && hit(right)).toBe(true);
  await page.elementLocator(right).click();
  await expect.element(page.getByText(t.projectSession, { exact: true })).toBeVisible();
  await page.elementLocator(right).click();
  await page.elementLocator(left).click();
  await expect.element(button(t.newSession)).toBeVisible();
  expect(hit(button("在新窗口查看").element())).toBe(true);
  await expect.poll(() => frame.clientWidth).toBe(1440 - document.querySelector(".desk-rail")!.clientWidth);
  await expect.poll(brandSize).toEqual([document.querySelector(".desk-rail")!.clientWidth, mark.offsetHeight]);
  expect(iconPositions()).toEqual(expandedIcons);
  await expect.poll(() => getComputedStyle(mark.querySelector("strong")!).visibility).toBe("hidden");
  await expect.poll(() => getComputedStyle(entry.querySelector("span")!).visibility).toBe("hidden");
  expect(gripEdge()).toBeCloseTo(rail.getBoundingClientRect().right, 0);
  expect(left.getBoundingClientRect().y).toBe(togglePosition.y);
  const compose = button(t.newSession).element();
  expect(getComputedStyle(compose).backgroundColor).toBe(getComputedStyle(brand).backgroundColor);
  expect(hit(compose)).toBe(true);
  expect(compose.getBoundingClientRect().width).toBeGreaterThanOrEqual(40);
  expect(compose.querySelector("svg")!.getBoundingClientRect().width).toBeLessThan(compose.getBoundingClientRect().width);
  const directory = document.querySelector<HTMLElement>(".desk-level")!;
  const access = button("山岚笔记");
  await access.click();
  await expect.element(button(t.principles)).toBeVisible();
  await expect.element(button(t.specs)).toBeVisible();
  await access.click();
  expect(directory.inert).toBe(true);
  expect(frame.contentWindow === original).toBe(true);
  await button("展开侧栏").click();
  await expect.element(page.getByRole("searchbox", { name: "搜索空间" })).toBeVisible();
  expect(directory.getAttribute("aria-label")).toBe("空间");
  expect(frame.contentWindow === original).toBe(true);
  await button("收起侧栏").click();
  await expect.poll(() => directory.inert).toBe(true);
  await button("沉浸模式").click();
  await button("退出沉浸").click();
  expect(frame.contentWindow === original).toBe(true);
  await page.elementLocator(document.querySelector('[aria-label="语音输入"][title="语音输入"]')!).click();
  await capture("space-wide");
  const back = document.querySelector(".space-mast__actions button")!;
  expect(hit(back)).toBe(true);
  const header = document.querySelector<HTMLElement>(".space-mast__actions")!;
  const edge = document.querySelector<HTMLElement>(".board-shell")!;
  edge.dataset.theme = "dark";
  document.documentElement.style.setProperty("--appearance-ui-size", "18px");
  for (const width of [1170, 972, 840, 752, 404, 340]) {
    await page.viewport(width, 750);
    await expect.poll(() => window.innerWidth).toBe(width);
    await expect.element(button("展开侧栏")).toBeVisible();
    await expect.element(button(t.newSession)).toBeVisible();
    await expect.poll(() => hit(left) && hit(right)).toBe(true);
    expect(hit(back)).toBe(true);
    expect(hit(button("归档").element())).toBe(true);
    expect(header.scrollWidth, "mast " + width).toBeLessThanOrEqual(header.clientWidth + 1);
    const home = document.querySelector<HTMLElement>(".space-home")!;
    expect(home.scrollWidth).toBe(home.clientWidth);
    if (width <= 404) {
      expect(document.querySelector(".space-threads")!.clientHeight).toBeGreaterThanOrEqual(120);
      expect(home.scrollHeight).toBeGreaterThan(home.clientHeight);
    }
    if (width === 404) await showLights("brand-lights-folded");
    if (width === 1170 || width === 404) await capture("space-dark-" + width);
  }
  await page.viewport(850, 560);
  await expect.poll(() => rail.scrollHeight).toBe(rail.clientHeight);
  expect(hit(left) && hit(right)).toBe(true);
  await capture("brand-small");
  delete edge.dataset.theme;
  document.documentElement.style.removeProperty("--appearance-ui-size");
  await page.viewport(1440, 850);
  await button("展开侧栏").click();
  await page.elementLocator(back).click();
  await expect.element(button(t.newSession)).toBeVisible();
  expect(left.getAttribute("aria-expanded")).toBe("true");
  await button("成果").click();
  await button("全部实验").click();
  await expect.element(page.getByRole("heading", { name: "全部实验" })).toBeVisible();
  await expect.element(button("新建实验")).toBeVisible();
  const heading = page.getByRole("heading", { name: "全部实验" });
  const pageHeader = heading.element().closest("header")!;
  await expect.poll(() => pageHeader.getBoundingClientRect().left).toBeCloseTo(rail.getBoundingClientRect().right, 0);
  expect(document.querySelector(".desk-level")).toBeNull();
  expect(hit(right)).toBe(true);
  if (import.meta.env.VITE_CAPTURE_EXPLORATION) {
    await heading.hover();
    await Promise.all(document.getAnimations().filter(a => a.effect?.getTiming().iterations === 1).map(a => a.finished.catch(noop)));
    await page.screenshot({ path: "../../../../../.test-results/desk-experiments.png" });
  }
  await page.elementLocator(document.querySelector('[data-experiment-id] .experiment-open')!).click();
  const title = page.getByRole("heading", { name: "离线听写" });
  await expect.element(title).toBeVisible();
  await button("空间").click();
  await expect.element(title).not.toBeInTheDocument();
  await button("成果").click();
  await button("全部实验").click();
  await page.elementLocator(document.querySelector('[data-experiment-id] .experiment-open')!).click();
  await expect.element(title).toBeVisible();
  await view.unmount();
  expect(brandSize()).toEqual([0, 0]);
  invoke.mockRestore();
});

test("home reads just counts, then opens one session with topic threads and ungrouped ideas", async () => {
  const opened = vi.fn();
  const reads: string[] = [];
  mockIPC((command, args) => {
    if (command !== "read_project_ideas") return 0;
    const { kind, sessionId } = args as { kind: string; sessionId?: string };
    if (kind === "ideaCounts") return { a: { topics: 1, points: 3 } };
    reads.push(sessionId ?? "project");
    return {
      topics: [{ id: "t", title: "语音输入方式", summary: "优先支持键盘" }],
      points: [
        { id: "p", body: "按住空格录音", topics: ["t"], position: 1 },
        { id: "q", body: "松开后转写", topics: [], parent: "p", position: 2 },
        { id: "r", body: "支持离线模式", topics: [], position: 3 },
      ],
    };
  }, { shouldMockEvents: true });
  const work: Work = {
    current: { shelf: "recent" }, go: noop, zh: true, project: "P", loading: false, error: false,
    retry: noop, recent: [], index: { spaces: [], profiles: [], links: [] }, open: opened, save: vi.fn(),
    catalog: { ...emptyCatalog, conversations: [
      { id: "a", title: "听写", space: null, running: false, pending: false, lastTurn: base, dispatchOrigin: null },
      { id: "b", title: "批注修改", space: null, running: false, pending: false, dispatchOrigin: "a" },
    ] },
  };
  await render(<WorkPage work={work} chat={chat} />);
  const count = page.getByRole("button", { name: "查看全部 3 个想法 · 听写" });
  await expect.element(count).toBeVisible();
  expect(reads).toEqual([]);
  expect(document.querySelector(".timeline-heading")?.textContent).not.toContain("按住空格录音");
  expect(document.querySelectorAll(".timeline-session")).toHaveLength(1);
  await page.getByRole("button", { name: "查看 1 个讨论方向 · 听写" }).click();
  await expect.element(page.getByText("松开后转写")).toBeVisible();
  expect(reads).toEqual(["a"]);
  expect(opened).not.toHaveBeenCalled();
  await page.getByText("未归类").click();
  await expect.element(page.getByText("支持离线模式")).toBeVisible();
  await page.getByRole("searchbox").fill("转写");
  await expect.element(page.getByText("按住空格录音")).toBeVisible();
  await page.getByRole("button", { name: "关闭" }).click();
  await count.click();
  await expect.element(page.getByText("支持离线模式")).toBeVisible();
  await expect.element(page.getByText("按住空格录音")).toBeVisible();
  expect(document.querySelectorAll(".session-idea-list p")).toHaveLength(3);
});
