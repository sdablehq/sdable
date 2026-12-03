import { afterEach, expect, test, vi } from "vitest";
import { flushSync } from "react-dom";
import { cleanup, render as renderComponent } from "vitest-browser-react/pure";
import { ChangeQueryRequests, changeQueryKey } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import type { ChangeListQuery, ChangeQueryPage } from "../../types/changeQuery";
import type { ChangeSummaryProjection } from "../../types/projection";
import { useChangeQueryPage } from "./useChangeQueryPage";

const transport = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, owner: null as ReturnType<typeof createProjectStore> | null }));
vi.mock("../../state/project/changeQueries", () => ({ changeQueries: new Proxy({}, {
  get: (_target, key) => Reflect.get(transport.cache!, key).bind(transport.cache),
}) }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => transport.owner }));
let host: HTMLDivElement;
afterEach(async () => { await cleanup(); transport.cache?.releaseProject("P"); });
const range = { start: "2026-10-01T00:00:00", end: "2026-11-01T00:00:00" };
const item = (id: string, stage: "Draft" | "Running") => ({ change: { id, stage } } as ChangeSummaryProjection);

function mount() {
  const owner = createProjectStore("P"); transport.owner = owner;
  const reads: ChangeListQuery[] = [];
  const metadataError = new Error("Draft metadata offline");
  let fail = true;
  const cache = new ChangeQueryRequests(async (_p, query) => {
    reads.push(query);
    return { items: [item(query.stage === "Draft" ? "draft" : "run", query.stage as "Draft" | "Running")],
      matchedCount: 2, totalCount: 2, nextCursor: query.cursor ? "older" : "history", version: "v",
      ...(query.stage === "Running" ? { hasStoppableChanges: true } : {}) } satisfies ChangeQueryPage;
  }, () => owner, undefined, undefined, async (_p, ids, queries) => {
    return queries.map(query => query.stage === "Draft" && ids.includes("draft") ? ["draft"] : []);
  }, async (_p, queries) => {
    if (fail) throw metadataError;
    return queries.map(q => ({ matchedCount: 2, totalCount: 2, ...(q.stage === "Running" ? { hasStoppableChanges: true } : {}) }));
  });
  transport.cache = cache;
  const values = {} as Record<"Draft" | "Running", ReturnType<typeof useChangeQueryPage>>;
  function Column({ stage }: { stage: "Draft" | "Running" }) {
    const value = useChangeQueryPage("P", { stage, limit: 20 }, range); values[stage] = value;
    return <section aria-label={stage}>
      {value.error ? <span role="alert">{stage} failed</span> : null}
      <button onClick={value.retry}>Retry {stage}</button>
      <button disabled={!value.canPaginate} onClick={value.next}>Next {stage}</button>
      {stage === "Running" && !value.loading && !value.error && !value.page?.stopError && value.page?.hasStoppableChanges
        ? <button>Stop All</button> : null}
    </section>;
  }
  host = document.body.appendChild(document.createElement("div"));
  const workspace = createWorkspaceStore();
  const render = (running: boolean) => renderComponent(<WorkspaceStoreContext.Provider value={workspace}>
    <Column stage="Draft" />{running ? <Column stage="Running" /> : null}
  </WorkspaceStoreContext.Provider>, { container: host });
  return { owner, cache, values, reads, render, recover: () => { fail = false; }, metadataError };
}

test("metadata failure stays in Draft while Running can page and stop", async () => {
  const h = mount();
  await h.render(false);
  await vi.waitFor(() => expect(h.values.Draft.canPaginate).toBe(true));
  const draftPage = h.values.Draft.page;
  h.cache.invalidate("P", "draft", 10);
  await vi.waitFor(() => expect(h.values.Draft.error).not.toBeNull());
  await h.render(true);
  await vi.waitFor(() => expect(h.values.Running.canPaginate).toBe(true));
  expect(h.values.Running.error).toBeNull();
  expect(h.values.Draft.page?.items).toBe(draftPage?.items);
  expect(h.values.Draft.canPaginate).toBe(false);
  expect(host.querySelectorAll('[role="alert"]').length).toBe(1);
  expect(host.textContent).toContain("Stop All");
  const runningFirst = h.reads.filter(q => q.stage === "Running")[0]!;
  flushSync(() => h.values.Running.next());
  await vi.waitFor(() => expect(h.reads.some(q => q.stage === "Running" && q.cursor === "history")).toBe(true));
  await vi.waitFor(() => expect(h.values.Running.canPaginate).toBe(true));
  expect(h.values.Running.error).toBeNull();
  expect(host.textContent).toContain("Stop All");
  const runningPage = h.values.Running.page;
  const runningReads = h.reads.filter(q => q.stage === "Running").length;
  h.recover(); flushSync(() => h.values.Draft.retry());
  await vi.waitFor(() => expect(h.values.Draft.error).toBeNull());
  await vi.waitFor(() => expect(h.values.Draft.canPaginate).toBe(true));
  expect(h.values.Running.page).toBe(runningPage);
  expect(h.values.Running.hasPrevious).toBe(true);
  expect(h.reads.filter(q => q.stage === "Running").length).toBe(runningReads);
  expect(host.textContent).toContain("Stop All");
  expect(h.owner.store.getState().queryPages[changeQueryKey(runningFirst)]?.error).toBeNull();
});
