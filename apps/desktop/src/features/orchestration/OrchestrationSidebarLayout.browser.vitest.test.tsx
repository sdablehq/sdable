import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { locales, type Locale } from "../../i18n/locales";
import { applicationStore } from "../../state/application/applicationStore";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { orchestrationCopy } from "./orchestrationCopy";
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
const initialLocale = applicationStore.getState().locale;
let viewport = { width: 1280, height: 800 };
afterEach(async () => {
  await cleanupReact();
  for (const project of hooks.owners.keys()) hooks.cache?.releaseProject(project);
  hooks.owners.clear();

  clearMocks();
  applicationStore.setState({ locale: initialLocale });
  document.documentElement.style.removeProperty("--appearance-ui-size");
  await page.viewport(viewport.width, viewport.height);
});

const noop = () => {};
function draftScenario(locale: Locale) {
  const change = { ...changeFixture({ projectId: "P", id: "prepared", stage: "Draft", title: "Draft changes with a long title" }), hasDescription: true };
  const save = vi.fn((_args: unknown) => ({ changeId: change.id, marked: true, revision: 1 }));
  save.mockImplementationOnce(() => { throw new Error("实际保存失败"); });
  return { locale, change, save, advance: vi.fn(), open: vi.fn() };
}

async function mountBoard(width: number, uiSize: number, humanStartCount = 0, draft?: ReturnType<typeof draftScenario>) {
  const locale = draft?.locale ?? "zh-CN";
  applicationStore.setState({ locale });
  await page.viewport(width, 800);
  await vi.waitFor(() => { if (innerWidth !== width) throw new Error("viewport not applied"); });
  document.documentElement.style.setProperty("--appearance-ui-size", `${uiSize}px`);
  hooks.owners.set("P", createProjectStore("P"));
  hooks.cache = new ChangeQueryRequests(async (_, query) => {
    const items = draft && query.stage === "Draft" ? [{ change: draft.change }] : [];
    return { items, matchedCount: items.length, totalCount: items.length, nextCursor: null, version: "layout" };
  }, project => hooks.owners.get(project)!);
  mockIPC((command, args) => {
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "set_change_prepared" && draft) return draft.save(args);
    if (command === "get_orchestration") return { snapshot: { configuration: { projectId: "P", revision: 0, workLimit: 2, blockedLimit: 2, authorization: null }, tasks: humanStartCount ? [{ id: "task", changeId: "change", group: "blocked", waitingReason: "humanDecision", handedOver: false, humanStart: { id: "human-play", kind: "humanStart", state: "accepted", source: { kind: "human", commandId: "human-play", startedAtMs: 1, reason: "blockedChangePlay" }, result: null } }] : [], requests: [], markers: [], backpressure: false, humanStartCount }, paused: true, failure: null, merged: [] };
    if (command === "read_empty_initiatives") return [];
    if (command === "get_projection_invalidation_revision") return 0;
    return 0;
  }, { shouldMockEvents: true });
  const workspace = createWorkspaceStore();
  container = document.body.appendChild(document.createElement("div"));

  (await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
      <ProjectBoard project={{ id: "P", name: "Layout", sourcePath: "/fixture", managementPath: "/fixture/.sdable", sdablePath: "/fixture/.sdable", gitStatus: "existing", available: true }}
        loadingChanges={false} selectedChangeId={null} changeStageLabel={stage => stage} onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => true} onAdvanceDraft={draft?.advance ?? noop} onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={draft?.open ?? noop}
        sessionDropChangeId={null} onCreateChange={noop} activeSessionSpace="changes" onOpenBehavior={noop} onCloseBehavior={noop}
        behaviorPanel={null} behaviorCount={null} behaviorHeaderActions={null} behaviorContent={null} chatRail={null} settingsOpen={false} onOpenSettings={noop} locale={locale} t={locales[locale]} />
    </WorkspaceStoreContext.Provider>, { container: container! }));
  await vi.waitFor(() => { if (!document.querySelector(".orchestration-control")) throw new Error("managed block not mounted"); });
  await new Promise<void>(resolve => requestAnimationFrame(() => requestAnimationFrame(() => resolve())));
  return readGeometry();
}

test.each(["zh-CN", "en-US"] as const)("%s 窄窗真实 Draft 在保存失败和重试后仍可独立准备、启动", async locale => {
  const draft = draftScenario(locale);
  await mountBoard(760, 14, 0, draft);
  const input = page.getByRole("checkbox", { name: orchestrationCopy[locale].prepared });
  await expect.element(input).toBeEnabled();
  const card = container!.querySelector<HTMLElement>(".board-column--draft .board-card-shell")!;
  const start = card.querySelector<HTMLButtonElement>(".board-card__actions button")!;
  const checkbox = card.querySelector<HTMLInputElement>(".prepared-control__input")!;
  expect(start).toHaveAccessibleName(locales[locale].startChange);
  checkbox.focus();
  await userEvent.keyboard(" ");
  await expect.poll(() => card.querySelector(".prepared-control__error")?.textContent).toContain("实际保存失败");
  expect(checkbox.checked).toBe(false);
  expect(draft.save).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({
    projectId: "P", changeId: draft.change.id, expectedMarkerRevision: 0, marked: true,
  }));
  const error = card.querySelector<HTMLElement>(".prepared-control__error")!;
  expect(error.getBoundingClientRect().top).toBeGreaterThanOrEqual(checkbox.closest("label")!.getBoundingClientRect().bottom);
  expect(error.getBoundingClientRect().bottom).toBeLessThanOrEqual(start.getBoundingClientRect().top);
  await userEvent.click(card.querySelector<HTMLElement>(".prepared-control__box")!);
  await expect.element(input).toBeChecked();
  expect(draft.save).toHaveBeenCalledTimes(2);
  expect(card.querySelector(".prepared-control__error")).toBeNull();
  expect(draft.advance).not.toHaveBeenCalled();
  const check = card.querySelector<HTMLElement>(".prepared-control__check")!;
  await expect.poll(() => getComputedStyle(check).opacity).toBe("1");
  for (const size of [14, 20, 24]) {
    document.documentElement.style.setProperty("--appearance-ui-size", `${size}px`);
    const bounds = card.getBoundingClientRect();
    expect(card.scrollWidth).toBeLessThanOrEqual(card.clientWidth);
    for (const element of [check, checkbox.closest("label")!, start]) {
      const rect = element.getBoundingClientRect();
      expect(rect.top).toBeGreaterThanOrEqual(bounds.top);
      expect(rect.bottom).toBeLessThanOrEqual(bounds.bottom);
      expect(rect.left).toBeGreaterThanOrEqual(bounds.left);
      expect(rect.right).toBeLessThanOrEqual(bounds.right);
    }
  }
  checkbox.focus();
  await userEvent.tab();
  expect(document.activeElement).toBe(start);
  await userEvent.keyboard("{Enter}");
  expect(draft.advance).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: draft.change.id }));
  expect(draft.open).not.toHaveBeenCalled();
});

function readGeometry() {
  const nav = document.querySelector<HTMLElement>(".desk-level")!;
  const navRect = nav.getBoundingClientRect();
  const navLinks = [...document.querySelectorAll<HTMLElement>(".desk-entry")].map(link => ({
    text: link.textContent,
    iconLeft: link.querySelector("svg")!.getBoundingClientRect().left,
    textLeft: link.querySelector("span")!.getBoundingClientRect().left,
  }));
  const block = document.querySelector<HTMLElement>(".orchestration-control")!;
  const blockRect = block.getBoundingClientRect();
  const blockStyle = getComputedStyle(block);
  const header = block.querySelector<HTMLElement>(".orchestration-control__header")!;
  const title = header.querySelector<HTMLElement>(".orchestration-control__title")!;
  const titleRange = document.createRange();
  titleRange.selectNodeContents(title);
  const buttons = [...header.querySelectorAll<HTMLButtonElement>(".orchestration-control__actions button")].map(button => {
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
  expect(navLinks.map(link => link.text)).toEqual(["看板", "全部变更", "已取消"]);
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
  expect(buttons).toHaveLength(1);
  for (const button of buttons) {
    expect(button.left).toBeGreaterThanOrEqual(blockRect.left);
    expect(button.right).toBeLessThanOrEqual(blockRect.right);
    expect(button.right - button.left).toBeGreaterThanOrEqual(24);
  }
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
  await expect.element(page.getByRole("button", { name: /自动工作 0\/2.*1 人工启动.*阻塞 1\/2/ })).toBeVisible();
});
