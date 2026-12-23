import { useRef, useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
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
import "../../styles/app.scss";

const originalUiSize = document.documentElement.style.getPropertyValue("--appearance-ui-size");
let container: HTMLElement | undefined;
let projectId: string;
afterEach(async () => {
  await cleanupReact();
  document.documentElement.style.setProperty("--appearance-ui-size", originalUiSize);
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

function ListFixture({ zh = false }) {
  const [visible, setVisible] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  return <>
    <button ref={trigger} type="button" onClick={() => setVisible(true)}>All changes</button>
    <main className="board-main board-main--list" style={{ height: 440, width: 720 }}>
      <ProjectChangeList projectId={projectId} visible={visible} onClose={() => {
        setVisible(false);
        trigger.current?.focus();
      }} onOpenChange={vi.fn()} stageLabel={stage => stage} t={locales[zh ? "zh-CN" : "en-US"]} />
    </main>
  </>;
}

test.each([12, 14])("选择全部变更后聚焦搜索，Escape 回到导航，UI %i", async size => {
  projectId = "drawer:" + crypto.randomUUID();
  const workspace = createWorkspaceStore();
  workspace.selectProject(projectId);
  mockIPC(command => {
    if (command === "query_changes") return { items: [], page: 1, nextCursor: null, totalCount: 0, matchedCount: 0, version: "empty" };
    if (command === "get_change_summary_sync_revisions") return [];
    throw new Error(command);
  }, { shouldMockEvents: true });
  const { container: host } = await renderReact(<WorkspaceStoreContext.Provider value={workspace}>
    <ListFixture zh />
  </WorkspaceStoreContext.Provider>);
  document.documentElement.style.setProperty("--appearance-ui-size", `${size}px`);
  const trigger = host.querySelector("button")!;
  expect(host.querySelector(".project-change-list__trigger")).toBeNull();
  trigger.focus();
  await userEvent.keyboard("{Enter}");
  await expect.element(page.getByRole("searchbox")).toHaveFocus();
  await userEvent.keyboard("{Escape}");
  await expect.element(page.getByRole("searchbox")).not.toBeInTheDocument();
  expect(document.activeElement).toBe(trigger);
});

test("opens lazily, shows the first read, and reuses the selected page on reopen", async () => {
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
    <ListFixture />
  </WorkspaceStoreContext.Provider>, { container: container! });
  await vi.advanceTimersByTimeAsync(220);
  expect(reads).toBe(0);
  await page.getByRole("button", { name: "All changes" }).click();
  await expect.element(page.getByRole("status")).toBeVisible();
  await expect.element(page.getByRole("status")).toHaveAttribute("aria-busy", "true");
  await expect.poll(() => reads).toBe(1);
  await emit("sdable-change-summaries-changed", {
    projectId, revision: 1, changeId: "another-change", membership: true,
  });
  first.resolve(result);
  await expect.element(page.getByRole("button", { name: "Cached change" })).toBeVisible();
  await page.getByRole("button", { name: locales["en-US"].backToBoard }).click();
  await page.getByRole("button", { name: "All changes" }).click();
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
