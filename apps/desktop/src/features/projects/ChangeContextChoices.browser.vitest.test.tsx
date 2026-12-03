import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { useState } from "react";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { ChangeQueryRequests } from "../../actions/changeQueryRequests";
import { createProjectStore } from "../../state/project/projectStore";
import { createWorkspaceStore } from "../../state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../state/workspace/useWorkspaceStore";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ChangeListQuery, ChangeQueryPage } from "../../types/changeQuery";
import { locales } from "../../i18n/locales";
import { ChangeContextChoices } from "./ChangeContextChoices";
import "../../styles/app.scss";

const state = vi.hoisted(() => ({ cache: null as ChangeQueryRequests | null, projects: new Map<string, ReturnType<typeof createProjectStore>>() }));
vi.mock("../../state/project/changeQueries", () => ({ changeQueries: new Proxy({}, {
  get: (_target, key) => Reflect.get(state.cache!, key).bind(state.cache),
}) }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: (id: string) => state.projects.get(id) }));
type Read = { project: string; query: ChangeListQuery; resolve: (value: ChangeQueryPage) => void; reject: (error: Error) => void };
let reads: Read[];

let host: HTMLDivElement;
let workspace: ReturnType<typeof createWorkspaceStore>;
function Choices({ project }: { project: string }) {
  const [selected, select] = useState<string[]>([]);
  return <WorkspaceStoreContext.Provider value={workspace}><ChangeContextChoices projectId={project} t={locales["en-US"]}
    ownerId={null} selectedIds={selected} onChange={select} emptyLabel="No changes" /></WorkspaceStoreContext.Provider>;
}
const render = async (project = "A") => await renderReact(<Choices project={project} />, { container: host! });
const takeRead = async () => { await vi.waitFor(() => expect(reads.length).toBeGreaterThan(0)); return reads.shift()!; };
function result(title: string, nextCursor: string | null = null): ChangeQueryPage {
  return { items: Array.from({ length: 16 }, (_, index) => ({ ...changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } }),
    change: changeFixture({ id: `change-${index}`, projectId: "A", stage: "Draft", title: `${title} ${index}` }) })),
    nextCursor, matchedCount: 32, totalCount: 32, version: "current" };
}
beforeEach(async () => {
  reads = [];
  for (const id of ["A", "B"]) state.projects.set(id, createProjectStore(id));
  state.cache = new ChangeQueryRequests((project, query) => new Promise((resolve, reject) => reads.push({ project, query, resolve, reject })), id => state.projects.get(id)!);
  workspace = createWorkspaceStore();
  mockIPC(async command => {
    if (command === "get_change_summary") return { title: "Selected change" };
    if (command === "get_projection_invalidation_revision") return 0;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  host = document.body.appendChild(document.createElement("div"));
  await render();
});
afterEach(async () => {
  await cleanupReact();
  for (const id of state.projects.keys()) state.cache!.releaseProject(id);
  state.projects.clear(); clearMocks();
});

test("background refresh preserves selected choices and their scroll position", async () => {
  (await takeRead()).resolve(result("Existing"));
  await userEvent.click(page.getByRole("checkbox").first());
  const options = host.querySelector<HTMLElement>('[role="group"]')!;
  options.scrollTop = 40;
  const before = { top: options.getBoundingClientRect().top, height: options.getBoundingClientRect().height, scroll: options.scrollTop };
  state.cache!.invalidate("A", null, 1);
  const refresh = await takeRead();
  await expect.element(page.getByRole("checkbox").first()).toBeChecked();
  expect({ top: options.getBoundingClientRect().top, height: options.getBoundingClientRect().height, scroll: options.scrollTop }).toEqual(before);
  refresh.resolve(result("Existing"));
  await vi.waitFor(() => expect(host.querySelector('[aria-busy="true"]')).toBeNull());
  expect({ top: options.getBoundingClientRect().top, height: options.getBoundingClientRect().height, scroll: options.scrollTop }).toEqual(before);
  await expect.element(page.getByRole("checkbox").first()).toBeChecked();
});

test("background read failure retains choices and explicit retry updates them", async () => {
  (await takeRead()).resolve(result("Existing"));
  await expect.element(page.getByText("Existing 0", { exact: true })).toBeVisible();
  state.cache!.invalidate("A", null, 1);
  (await takeRead()).reject(new Error("Read failed"));
  await expect.element(page.getByText("Existing 0", { exact: true })).toBeVisible();
  await userEvent.click(page.getByRole("button", { name: "Retry", exact: true }));
  (await takeRead()).resolve(result("Updated"));
  await expect.element(page.getByText("Updated 0", { exact: true })).toBeVisible();
  await expect.element(page.getByRole("alert")).not.toBeInTheDocument();
});

test("pagination reads the next page and an expired cursor returns to the first page", async () => {
  (await takeRead()).resolve(result("First", "page-2"));
  await userEvent.click(page.getByRole("button", { name: "Next page", exact: true }));
  (await takeRead()).reject(new Error("CHANGE_CURSOR_EXPIRED"));
  (await takeRead()).resolve(result("Current"));
  await expect.element(page.getByText("Current 0", { exact: true })).toBeVisible();
  await expect.element(page.getByRole("button", { name: "Back to latest", exact: true })).not.toBeInTheDocument();
});

test("switching projects fences late answers and preserves a successful empty result", async () => {
  (await takeRead()).resolve(result("Previous"));
  await expect.element(page.getByText("Previous 0", { exact: true })).toBeVisible();
  state.cache!.invalidate("A", null, 1);
  const old = await takeRead();
  await render("B");
  await expect.element(page.getByText("Previous 0", { exact: true })).not.toBeInTheDocument();
  (await takeRead()).resolve({ ...result("Unused"), items: [] });
  old.resolve(result("Late"));
  await expect.element(page.getByText("No changes", { exact: true })).toBeVisible();
  state.cache!.invalidate("B", null, 2);
  (await takeRead()).resolve({ ...result("Unused"), items: [] });
  await expect.element(page.getByText("No changes", { exact: true })).toBeVisible();
});
