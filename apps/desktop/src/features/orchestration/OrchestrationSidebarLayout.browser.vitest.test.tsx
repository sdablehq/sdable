import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { locales } from "../../i18n/locales";
import { ProjectBoard } from "../projects/ProjectBoard";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

const hooks = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, owners: new Map<string, ReturnType<typeof createProjectStore>>() }));
vi.mock("../../state/project/changeQueries", () => ({
  changeQueries: new Proxy({}, {
    get: (_target, key) => Reflect.get(hooks.cache!, key).bind(hooks.cache),
  }),
}));
vi.mock("../../state/project/useProjectStore", () => ({
  useProjectScope: (projectId: string | null) => hooks.owners.get(projectId ?? "P"),
  useProjectData: () => ({ loading: false, error: null }),
}));

let container: HTMLDivElement | undefined;
let viewport = { width: 1280, height: 800 };
afterEach(async () => {
  await cleanupReact();
  for (const project of hooks.owners.keys()) hooks.cache?.releaseProject(project);
  hooks.owners.clear();

  clearMocks();
  document.documentElement.style.removeProperty("--appearance-ui-size");
  await page.viewport(viewport.width, viewport.height);
});

const noop = () => {};
const t = locales["zh-CN"];

async function mountBoard(width: number, uiSize: number, humanStartCount = 0) {
  await page.viewport(width, 800);
  await vi.waitFor(() => { if (innerWidth !== width) throw new Error("viewport not applied"); });
  document.documentElement.style.setProperty("--appearance-ui-size", `${uiSize}px`);
  hooks.owners.set("P", createProjectStore("P"));
  hooks.cache = new ChangeQueryRequests(async () => ({ items: [], matchedCount: 0, totalCount: 0, nextCursor: null, version: "layout" }), project => hooks.owners.get(project)!);
  mockIPC((command) => {
    if (command === "get_orchestration") return { snapshot: { configuration: { projectId: "P", revision: 0, paused: true, pauseReason: "initial", workLimit: 2, blockedLimit: 2, authorization: null }, tasks: humanStartCount ? [{ id: "task", changeId: "change", group: "blocked", waitingReason: "humanDecision", handedOver: false, humanStart: { id: "human-play", kind: "humanStart", state: "accepted", source: { kind: "human", commandId: "human-play", startedAtMs: 1, reason: "blockedChangePlay" }, result: null } }] : [], requests: [], markers: [], backpressure: false, humanStartCount }, failure: null, merged: [] };
    if (command === "get_projection_invalidation_revision") return 0;
    return 0;
  }, { shouldMockEvents: true });
  const workspace = createWorkspaceStore();
  container = document.body.appendChild(document.createElement("div"));

  (await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
      <ProjectBoard project={{ id: "P", name: "Layout", sourcePath: "/fixture", managementPath: "/fixture/.sdable", sdablePath: "/fixture/.sdable", gitStatus: "existing", available: true }}
        loadingChanges={false} selectedChangeId={null} changeStageLabel={stage => stage} onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => true} onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={noop}
        sessionDropChangeId={null} onCreateChange={noop} activeSessionSpace="changes" onOpenBehavior={noop} onCloseBehavior={noop}
        behaviorPanel={null} behaviorCount={null} behaviorHeaderActions={null} behaviorContent={null} chatRail={null} settingsOpen={false} onOpenSettings={noop} t={t} />
    </WorkspaceStoreContext.Provider>, { container: container! }));
  await vi.waitFor(() => { if (!document.querySelector(".orchestration-control")) throw new Error("managed block not mounted"); });
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  return readGeometry();
}

function readGeometry() {
  const nav = document.querySelector<HTMLElement>(".board-nav")!;
  const navRect = nav.getBoundingClientRect();
  const navLinks = [...document.querySelectorAll<HTMLElement>(".board-nav__link")].map(link => ({
    text: link.textContent,
    iconLeft: link.querySelector("svg")!.getBoundingClientRect().left,
    textLeft: link.querySelector("span")!.getBoundingClientRect().left,
  }));
  const block = document.querySelector<HTMLElement>(".orchestration-control")!;
  const blockRect = block.getBoundingClientRect();
  const blockStyle = getComputedStyle(block);
  const header = block.querySelector<HTMLElement>(".orchestration-control__header")!;
  const title = header.querySelector("strong")!;
  const titleRange = document.createRange();
  titleRange.selectNodeContents(title);
  const buttons = [...header.querySelectorAll<HTMLButtonElement>("button")].map(button => {
    const rect = button.getBoundingClientRect();
    return { label: button.getAttribute("aria-label"), left: rect.left, right: rect.right, top: rect.top, bottom: rect.bottom };
  });
  const counts = block.querySelector<HTMLElement>(".orchestration-control__counts")!;
  const separator = block.querySelector<HTMLElement>(".orchestration-control__separator")!.getBoundingClientRect();
  const countsItems = [...counts.children].filter(child => !child.classList.contains("orchestration-control__separator"));
  return {
    navRect, blockRect, blockStyle, header, title, buttons, counts, separator, countsItems, navLinks,
    titleLeft: title.getBoundingClientRect().left,
    titleTextWidth: titleRange.getBoundingClientRect().width,
    blockIconLeft: block.querySelector("svg")!.getBoundingClientRect().left,
    countsHeight: counts.getBoundingClientRect().height,
    countsLineHeight: Number.parseFloat(getComputedStyle(counts).lineHeight),
  };
}

function expectAligned(geometry: Awaited<Awaited<ReturnType<typeof mountBoard>>>) {
  const { navRect, blockRect, blockStyle, navLinks, titleLeft, blockIconLeft } = geometry;
  const outerLeft = blockRect.left - navRect.left;
  const outerRight = navRect.right - blockRect.right;
  expect(navLinks.map(link => link.text)).toEqual(["看板", "Cancelled", "原则", "规范", "设置"]);
  for (const link of navLinks) {
    expect(Math.abs(link.iconLeft - blockIconLeft)).toBeLessThanOrEqual(1);
    expect(Math.abs(link.textLeft - titleLeft)).toBeLessThanOrEqual(1);
  }
  expect(Math.abs(outerLeft - outerRight)).toBeLessThanOrEqual(1);
  expect(Math.abs(blockRect.left - (navRect.left + blockIconLeft) / 2)).toBeLessThanOrEqual(1);
  expect(Math.abs(Number.parseFloat(blockStyle.paddingLeft) - outerLeft)).toBeLessThanOrEqual(1);
  expect(geometry.header.scrollWidth).toBeLessThanOrEqual(geometry.header.clientWidth);
}

function expectButtonsInside(geometry: Awaited<Awaited<ReturnType<typeof mountBoard>>>) {
  const { blockRect, buttons } = geometry;
  expect(buttons).toHaveLength(2);
  for (const button of buttons) {
    expect(button.left).toBeGreaterThanOrEqual(blockRect.left);
    expect(button.right).toBeLessThanOrEqual(blockRect.right);
    expect(button.right - button.left).toBeGreaterThanOrEqual(24);
  }
  expect(buttons[0]!.right).toBeLessThanOrEqual(buttons[1]!.left);
}

test("默认侧栏中托管块边界取导航图标左边缘的中点，图标与文字对齐导航且按钮完整可见", async () => {
  const geometry = await mountBoard(1280, 14);
  expect(geometry.navRect.width).toBe(176);
  expectAligned(geometry);
  expectButtonsInside(geometry);
  expect(geometry.titleTextWidth).toBeLessThanOrEqual(geometry.title.clientWidth + 1);
  expect(geometry.counts.getBoundingClientRect().top).toBeGreaterThanOrEqual(geometry.header.getBoundingClientRect().bottom);
  expect(geometry.countsHeight).toBeLessThanOrEqual(geometry.countsLineHeight + 1);
  expect(geometry.separator.width).toBeGreaterThan(0);
  expect(geometry.countsItems).toHaveLength(2);
  expect(geometry.counts.textContent).toBe("工作 0/2阻塞 0/2");
});

test.each([16, 20, 24])("字号 %i 时托管块对齐导航且按钮完整可见", async uiSize => {
  const geometry = await mountBoard(1280, uiSize);
  expectAligned(geometry);
  expectButtonsInside(geometry);
  expect(geometry.counts.getBoundingClientRect().top).toBeGreaterThanOrEqual(geometry.header.getBoundingClientRect().bottom);
});

test("人工启动计数区分自动工作和人工启动", async () => {
  const geometry = await mountBoard(1280, 14, 1);
  expect(geometry.countsItems.map(item => item.textContent?.trim())).toEqual(["0/2 +1人工启动", "1/2"]);
  await expect.element(page.getByRole("group", { name: /自动工作 0\/2.*1 人工启动/ })).toBeVisible();
  await expect.element(page.getByRole("group", { name: "阻塞 1/2", exact: true })).toBeVisible();
});
