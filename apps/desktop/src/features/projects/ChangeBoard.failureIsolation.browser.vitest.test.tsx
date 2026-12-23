import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { ProjectBoard } from "./ProjectBoard";
import { ChangeBoard } from "./ChangeBoard";
import { Tooltip } from "@base-ui/react/tooltip";
import type { ChangeListQuery } from "../../types/changeQuery";

const hooks = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, owner: null as ReturnType<typeof createProjectStore> | null }));
vi.mock("../../state/project/changeQueries", () => ({ changeQueries: new Proxy({}, {
  get: (_target, key) => Reflect.get(hooks.cache!, key).bind(hooks.cache),
}) }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => hooks.owner }));

let container: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact(); hooks.cache?.releaseProject("P");  });
const t = locales["zh-CN"];
const noop = () => {};

test("actual Board keeps Running controls usable while Draft identity fails", async () => {
  const owner = createProjectStore("P"); hooks.owner = owner;
  let failing = true, played = 0;
  const summary = (stage: "Draft" | "Running", page: string) => ({ ...changeRuntimeFixture({ state: stage === "Draft"
    ? { stage: "draft", activity: "editable" }
    : { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } }),
    change: { ...changeFixture({ projectId: "P", id: stage === "Draft" ? (page === "first" ? "draft" : `draft-${page}`) : `run-${page}`, stage }), hasDescription: true },
    ...(stage === "Running" ? { workRound: { playing: false, working: false, awaitingHuman: false, round: null, boundSessionIds: [] } } : {}) });
  const cache = new ChangeQueryRequests(async (_project, query) => ({
    items: query.stage === "Draft" || query.stage === "Running" ? [summary(query.stage, query.cursor ?? "first")] : [],
    matchedCount: 2, totalCount: 2, nextCursor: query.cursor ? null : "history", version: "v",
    ...(query.stage === "Running" ? { hasStoppableChanges: true } : {}),
  }), () => owner, undefined, undefined, async (_p, _ids, queries) => {
    if (failing) throw new Error("Draft identity unavailable");
    return queries.map(query => query.stage === "Draft" ? ["draft"] : []);
  }, async (_project, queries) => queries.map(query => ({ matchedCount: 2, totalCount: 2,
    ...(query.stage === "Running" ? { hasStoppableChanges: true } : {}) })));
  hooks.cache = cache;
  const workspace = createWorkspaceStore();
  container = document.body.appendChild(document.createElement("div"));
  await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
    <ProjectBoard project={{ id: "P", name: "Isolation", sourcePath: "/fixture", managementPath: "/fixture/.sdable", sdablePath: "/fixture/.sdable", gitStatus: "existing", available: true }}
      loadingChanges={false} selectedChangeId={null} changeStageLabel={stage => stage} onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => true} onAdvanceDraft={noop} onWorkRoundPlayback={async () => { played++; }} onPrepareAccept={noop} onOpenChange={noop}
      sessionDropChangeId={null} onCreateChange={noop} activeSessionSpace="changes"
      onOpenBehavior={noop} onCloseBehavior={noop} behaviorPanel={null} behaviorCount={null}
      behaviorHeaderActions={null} behaviorContent={null} chatRail={null} settingsOpen={false} onOpenSettings={noop} t={t} />
  </WorkspaceStoreContext.Provider>, { container: container! });
  const play = () => container!.querySelector<HTMLButtonElement>(`button[aria-label="${t.workRoundPlay}"]`);
  const loadMore = () => Array.from(container!.querySelectorAll<HTMLButtonElement>(".board-column--running button")).find(button => button.textContent === t.loadMore);
  const runningCards = () => container!.querySelectorAll(".board-column--running .board-card-shell").length;
  await vi.waitFor(() => expect(play()).not.toBeNull());
  await vi.waitFor(() => expect(container!.querySelectorAll(".board-column--draft .board-card-shell").length).toBe(1));
  cache.invalidate("P", "draft", 10);
  await vi.waitFor(() => expect(container!.querySelector(".board-column--draft")!.textContent).toContain("Draft identity unavailable"));
  await vi.waitFor(() => expect(loadMore()?.disabled).toBe(false));
  expect(container!.querySelector(".board-column--running")!.textContent).not.toContain("Draft identity unavailable");
  expect(play()).not.toBeNull();
  flushSync(() => loadMore()!.click());
  await vi.waitFor(() => expect(runningCards()).toBe(2));
  expect(container!.querySelector(".board-column--running")!.textContent).not.toContain(t.loadMore);
  await vi.waitFor(() => expect(play()).not.toBeNull());
  play()!.click(); expect(played).toBe(1);
  failing = false;
  const retry = Array.from(container!.querySelectorAll<HTMLButtonElement>(".board-column--draft button")).find(button => button.textContent === t.retry)!;
  flushSync(() => retry.click());
  await vi.waitFor(() => expect(container!.querySelector(".board-column--draft")!.textContent).not.toContain("Draft identity unavailable"));
  expect(runningCards()).toBe(2);
  await vi.waitFor(() => expect(play()).not.toBeNull());
});

test("Done first page, cursor continuation and membership updates issue zero counts", async () => {
  vi.stubGlobal("IntersectionObserver", undefined);
  const owner = createProjectStore("P"); hooks.owner = owner;
  const reads: ChangeListQuery[] = [], counts: ChangeListQuery[] = [];
  const first = changeFixture({ projectId: "P", id: "done-first", stage: "Done" });
  const older = changeFixture({ projectId: "P", id: "done-older", stage: "Done" });
  const cache = new ChangeQueryRequests(async (_project, query) => {
    reads.push(query);
    return {
      items: query.stage === "Done" ? [{ change: { ...(query.cursor ? older : first), hasDescription: true } }] : [],
      matchedCount: 0, totalCount: 0, countsDeferred: true, version: "v",
      nextCursor: query.stage === "Done" && !query.cursor ? "history" : null,
    };
  }, () => owner, undefined, undefined, async (_project, ids, queries) => {
    return queries.map(query => query.stage === "Done" ? ids : []);
  }, async (_project, queries) => {
    counts.push(...queries);
    return queries.map(() => ({ matchedCount: 0, totalCount: 0 }));
  });
  hooks.cache = cache;
  const workspace = createWorkspaceStore();
  container = document.body.appendChild(document.createElement("div"));
  try {
    await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
      <Tooltip.Provider><ChangeBoard view="current" projectId="P"
        range={{ start: "2026-10-01T00:00", end: "2026-10-31T23:59" }} refreshRevision={0}
        selectedChangeId={null} onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => false}
        onAdvanceDraft={noop} onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={noop} onOpenChangeById={noop}
        changeStageLabel={stage => stage} t={t} /></Tooltip.Provider>
    </WorkspaceStoreContext.Provider>, { container: container! });
    const done = () => container!.querySelector(".board-column--done")!;
    const doneReads = () => reads.filter(query => query.stage === "Done").map(query => query.cursor);
    await expect.poll(() => done().querySelectorAll(".board-card-shell").length).toBe(1);
    await expect.poll(() => counts.some(query => query.stage === "Running")).toBe(true);
    expect(done().querySelector(".board-column__count")).toBeNull();
    const more = [...done().querySelectorAll("button")].find(button => button.textContent === t.loadMore)!;
    await expect.poll(() => more.disabled).toBe(false);
    flushSync(() => more.click());
    await expect.poll(() => done().querySelectorAll(".board-card-shell").length).toBe(2);
    expect(doneReads()).toEqual([null, "history"]);

    cache.invalidate("P", "done-first", 20, { previousStage: "Done" });
    await expect.poll(() => doneReads()).toEqual([null, "history", null]);
    cache.invalidate("P", null, 21);
    await expect.poll(() => doneReads()).toEqual([null, "history", null, null]);
    await cache.reconcileResources("P");
    expect(counts.filter(query => query.stage === "Done")).toEqual([]);
  } finally {
    vi.unstubAllGlobals();
  }
});
