import { afterEach, expect, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { Tooltip } from "@base-ui/react/tooltip";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import type { ChangeListQuery, ChangeQueryPage } from "../../types/changeQuery";
import type { BoardChange, ChangeStage } from "../../types/change";
import type { PendingWorkRoundBlockers } from "../../types/projection";
import { AcceptInteractionProvider } from "./AcceptInteraction";
import { ChangeBoard, type ChangeBoardView } from "./ChangeBoard";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import "./board-query.scss";

const hooks = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, owner: null as ReturnType<typeof createProjectStore> | null }));
vi.mock("../../state/project/changeQueries", () => ({ changeQueries: new Proxy({}, {
  get: (_target, key) => Reflect.get(hooks.cache!, key).bind(hooks.cache),
}) }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => hooks.owner }));

let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
  hooks.cache?.releaseProject("P");

  clearMocks();
  createChange.mockClear();
  openChange.mockClear();
  vi.unstubAllGlobals();

  container = undefined;
});
const t = locales["zh-CN"];
const noop = () => {};
const createChange = vi.fn();
const openChange = vi.fn();
const range = { start: "2026-10-01T00:00", end: "2026-10-31T23:59" };
const relativeRange = { start: "now-7d", end: "now" };
const reading = t.boardColumnReading;
const updating = t.boardColumnUpdating;
const stale = t.changePageStale;

type Read = { query: ChangeListQuery; resolve: (page: ChangeQueryPage) => void; reject: (error: unknown) => void };
const reads: Read[] = [];

function stateFor(stage: ChangeStage) {
  return stage === "Cancelled" ? { stage: "cancelled" as const }
    : stage === "Done" ? { stage: "done" as const }
    : stage === "Ready" ? { stage: "ready" as const, acceptance: { kind: "awaitingHuman" as const } }
    : stage === "Running" ? { stage: "running" as const, activity: { kind: "idle" as const }, attention: null, notices: [] }
    : { stage: "draft" as const, activity: "editable" as const };
}

function pageFor(query: ChangeListQuery, changed: boolean): ChangeQueryPage {
  const stage = query.stage ?? "Draft";
  return {
    items: [{ ...changeRuntimeFixture({ state: stateFor(stage) }),
      change: { ...changeFixture({ projectId: "P", id: `card-${stage}`, title: `${changed ? "Updated" : "Existing"} ${stage}`, stage }), hasDescription: true } }],
    matchedCount: changed ? 4 : 3, totalCount: changed ? 6 : 5, nextCursor: null, version: changed ? "v2" : "v1",
  };
}

function installCache() {
  hooks.cache = new ChangeQueryRequests(async (_project, query) => new Promise<ChangeQueryPage>((resolve, reject) => {
    reads.push({ query, resolve, reject });
  }), () => hooks.owner!);
  reads.length = 0;
}

let workspace: ReturnType<typeof createWorkspaceStore> | undefined;

async function renderBoard(view: ChangeBoardView, boardRange: typeof range, onOpenBlocker?: (changeId: string, blocker: PendingWorkRoundBlockers) => void, isDraftRunnable: (change: BoardChange) => boolean = () => false, locale: keyof typeof locales = "zh-CN") {
  const t = locales[locale];
  if (view === "cancelled" && !container!.querySelector("header")) {
    const pageHeader = container!.appendChild(document.createElement("header"));
    pageHeader.className = "board-main__header workspace-page-header";
    const title = pageHeader.appendChild(document.createElement("div")).appendChild(document.createElement("h1"));
    title.className = "workspace-page-title";
    title.textContent = t.cancelledChanges;
  }
  const header = container!.querySelector<HTMLElement>("header > div");
  const host = header ? container!.querySelector("main") ?? container!.appendChild(document.createElement("main")) : container!;
  await renderReact(<WorkspaceStoreContext.Provider value={workspace!}>
    <Tooltip.Provider>
      <AcceptInteractionProvider t={t} desktop={false} projectId="P" operations={{}} executionFor={() => null}
        begin={() => true} finish={noop} dispatch={async () => {}}>
        <ChangeBoard view={view} cancelledHeader={header} projectId="P" range={boardRange} refreshRevision={0} selectedChangeId={null} onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={isDraftRunnable} onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}}
        locale={locale} onPrepareAccept={noop} onCreateChange={createChange} onOpenChange={openChange} onOpenChangeById={noop} onOpenBlocker={onOpenBlocker} changeStageLabel={stage => stage} t={t} />
      </AcceptInteractionProvider>
    </Tooltip.Provider>
  </WorkspaceStoreContext.Provider>, { container: host });
}

async function mount(view: ChangeBoardView, boardRange: typeof range = range, isDraftRunnable?: (change: BoardChange) => boolean,
  initiativeIPC?: (command: string, payload: unknown) => unknown) {
  vi.stubGlobal("IntersectionObserver", undefined);
  hooks.owner = createProjectStore("P");
  installCache();
  mockIPC(async (command, payload) => {
    if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
    if (command === "read_empty_initiatives" && !initiativeIPC) return [];
    if (command === "get_orchestration") return {
      snapshot: { configuration: { projectId: String((payload as { projectId?: string }).projectId), revision: 0,
        workLimit: 2, blockedLimit: 2, authorization: null },
      tasks: [], requests: [], markers: [], backpressure: false }, paused: true, failure: null, merged: [],
    };
    if (command === "get_projection_invalidation_revision") return 0;
    if (command === "read_ready_requirement_summaries") return [];
    if (initiativeIPC) return initiativeIPC(command, payload);
    throw new Error(`Unexpected card IPC: ${command}`);
  }, { shouldMockEvents: true });
  workspace = createWorkspaceStore();
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "1100px";

  await renderBoard(view, boardRange, undefined, isDraftRunnable);
  const columns = view === "cancelled" ? 1 : 4;
  await vi.waitFor(() => expect(reads.length).toBe(columns));
  return columns;
}

async function settleRun(changed: boolean) {
  const batch = reads.splice(0, reads.length);
  expect(batch.length).toBeGreaterThan(0);
  for (const read of batch) read.resolve(pageFor(read.query, changed));
  await vi.waitFor(() => expect(reads.length).toBe(0));
}

function headerLabels() {
  return [...container!.querySelectorAll<HTMLElement>(".board-column__header .tooltip-icon, header .tooltip-icon")].map(node => node.getAttribute("aria-label"));
}

function counts() {
  return [...container!.querySelectorAll<HTMLElement>(".board-column__count, header .board-main__count")].map(node => node.textContent);
}

function measure() {
  return [...container!.querySelectorAll<HTMLElement>(".board-column")].map(column => {
    const heading = column.querySelector<HTMLElement>(".board-column__header") ?? container!.querySelector("header")!;
    const header = heading.getBoundingClientRect();
    const cards = column.querySelector<HTMLElement>(".board-column__cards, .board-cancelled-grid")!.getBoundingClientRect();
    const slot = heading.querySelector<HTMLElement>(".board-column__status-slot")!.getBoundingClientRect();
    return { headerHeight: header.height, cardsOffset: cards.top - header.bottom, statusSlotWidth: slot.width };
  });
}

export { hooks, container, t, noop, createChange, openChange, range, relativeRange, reading, updating, stale, reads, stateFor, pageFor, renderBoard, mount, settleRun, headerLabels, counts, measure };
