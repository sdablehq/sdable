import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { emit } from "@tauri-apps/api/event";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { changeQueries } from "../../state/project/changeQueries";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ChangeQueryPage } from "../../types/changeQuery";
import { ProjectChangeList } from "./ProjectChangeList";


let container: HTMLElement | undefined;
let projectId: string;
afterEach(async () => {
  await cleanupReact();
  vi.useRealTimers();

  changeQueries.releaseProject(projectId);
  clearMocks();
});

function deferredPage() {
  let resolve!: (value: ChangeQueryPage) => void;
  let reject!: (error: Error) => void;
  const promise = new Promise<ChangeQueryPage>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}

test("opens lazily, animates the first read, and reuses the selected page on reopen", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  projectId = "drawer:" + crypto.randomUUID();
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  const { description: _description, requirements: _requirements, specImpacts: _impacts, ...change } =
    changeFixture({ id: "selected-change", projectId, stage: "Draft", title: "Cached change" });
  const { attempt: _attempt, actionExecutions: _actions, actionApplicability: _applicability, acceptProgress: _accept, ...runtime } =
    changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
  const result: ChangeQueryPage = {
    items: [{ ...runtime, change: { ...change, hasDescription: false } }],
    page: 1, nextCursor: null, totalCount: 1, matchedCount: 1, version: "initial",
  };
  let reads = 0;
  const first = deferredPage();
  const refresh = deferredPage();
  mockIPC(command => {
    if (command === "query_changes") {
      reads++;
      if (reads === 1) return first.promise;
      if (reads === 4) return refresh.promise;
      return result;
    }
    if (command === "get_change_summary_sync_revisions") return [];
    throw new Error(`Unexpected IPC: \${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
    <ProjectChangeList projectId={projectId} visible onOpenChange={() => {}} stageLabel={stage => stage} t={locales["en-US"]} />
  </WorkspaceStoreContext.Provider>, { container: container! });
  await vi.advanceTimersByTimeAsync(220);
  expect(reads).toBe(0);
  await page.getByRole("button", { name: "Expand list" }).click();
  await expect.element(page.getByRole("status")).toBeVisible();
  await expect.element(page.getByRole("status")).toHaveAttribute("aria-busy", "true");
  await expect.poll(() => reads).toBe(1);
  await emit("sdable-change-summaries-changed", {
    projectId, revision: 1, changeId: "another-change", membership: true,
  });
  first.resolve(result);
  await expect.element(page.getByRole("button", { name: "Cached change" })).toBeVisible();
  await page.getByRole("button", { name: "Collapse list" }).click();
  await page.getByRole("button", { name: "Expand list" }).click();
  await expect.element(page.getByRole("button", { name: "Cached change" })).toBeVisible();
  await vi.advanceTimersByTimeAsync(220);
  expect(reads).toBe(1);
  await page.getByRole("searchbox").fill("Cached");
  await expect.poll(() => reads).toBe(2);
  flushSync(() => workspace.filterChangeList(projectId, { page: 3 }));
  await expect.poll(() => reads).toBe(3);
  const search = page.getByRole("button", { name: "Search", exact: true });
  await expect.element(search).toBeEnabled();
  await search.click();
  await expect.poll(() => reads).toBe(4);
  const row = page.getByRole("button", { name: "Cached change" });
  await expect.element(row).toBeVisible();
  refresh.reject(new Error("Search unavailable"));
  await expect.element(page.getByRole("button", { name: "Retry" })).toBeVisible();
  await expect.element(row).toBeVisible();
});
