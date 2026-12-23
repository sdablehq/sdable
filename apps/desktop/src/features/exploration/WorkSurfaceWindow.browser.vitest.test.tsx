import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { page } from "vitest/browser";
import WorkSurfaceWindow from "../../SurfaceApp";

const { invoke, events } = vi.hoisted(() => ({
  invoke: vi.fn(),
  events: new Map<string, (event: { payload: { projectId: string; space: string } }) => void>(),
}));
vi.mock("../../lib/desktopInvoke", () => ({ invoke }));
vi.mock("../../lib/events", () => ({
  listen: async (key: string, listener: (payload: { payload: { projectId: string; space: string } }) => void) => {
    events.set(key, listener);
    return () => events.delete(key);
  },
}));

const changed = "sdable-exploration-updated";
const opened = "sdable-work-surface-changed";
const notice = { payload: { projectId: "p", space: "s" } };
const workspace = { id: "canvas", title: "Canvas", entry: "index.html", kind: "web", revision: 4 };
const report = { id: "r", title: "Findings", entry: "report.md", number: 1, kind: "document", available: true };
const manifest = {
  projectId: "p",
  space: "s",
  token: "first",
  selected: "canvas",
  zh: true,
  items: [
    { id: "canvas", title: "Layout", version: workspace },
    { id: "r", title: "Report", version: report },
  ],
};
const bundle = (item: string) => ({
  workspace: [],
  files: [item === "r" ? { path: "report.md", content: "# 试用记录" } : { path: "index.html", content: "<input>" }],
});
afterEach(async () => {
  await cleanup();
  expect(events.size).toBe(0);
  vi.resetAllMocks();
});

test("the detached viewer reads only its selection, preserving unaffected documents across updates", async () => {
  let latest: unknown = manifest;
  invoke.mockImplementation(async (_, { item }) => (item ? bundle(item) : latest));
  await render(<WorkSurfaceWindow />);
  await expect.element(page.getByRole("heading", { name: "试用记录" })).toBeVisible();
  const frame = () => document.querySelector("iframe");
  await expect.poll(() => frame()?.clientHeight).toBeGreaterThan(200);
  const original = frame()!;
  expect(original.sandbox.value).toBe("allow-scripts");
  expect(document.querySelector(".work-pair")).toBeNull();
  expect(invoke.mock.calls.filter(([, a]) => a.item).map(([, a]) => a)).toEqual([
    { item: "canvas", token: "first", revision: 4 },
    { item: "r", token: "first", revision: undefined },
  ]);
  const calls = invoke.mock.calls.length;
  events.get(changed)!({ payload: { projectId: "other", space: "s" } });
  events.get(changed)!({ payload: { projectId: "p", space: "another" } });
  expect(invoke).toHaveBeenCalledTimes(calls);
  await events.get(changed)!(notice);
  expect(frame() === original).toBe(true);
  latest = {
    ...manifest,
    items: [{ ...manifest.items[0], version: { ...workspace, revision: 5 } }, manifest.items[1]],
  };
  events.get(changed)!(notice);
  await expect.poll(() => !!frame() && frame() !== original).toBe(true);
  expect(invoke.mock.calls.filter(([, a]) => a.item === "r")).toHaveLength(1);
  expect(invoke.mock.calls.at(-1)?.[1]).toEqual({ item: "canvas", token: "first", revision: 5 });
  latest = { ...manifest, items: [{ id: "canvas", version: null, title: "" }] };
  events.get(changed)!(notice);
  await expect.element(page.getByText("内容已不可用")).toBeVisible();
  expect(frame()).toBeNull();
  latest = { ...manifest, token: "second", items: [manifest.items[1]], selected: "r" };
  events.get(opened)!(notice);
  await expect.element(page.getByRole("heading", { name: "试用记录" })).toBeVisible();
  expect(invoke.mock.calls.at(-1)?.[1].token).toBe("second");
  expect(invoke.mock.calls.every(([command]) => command === "read_work_surface")).toBe(true);
});

test("a late descriptor cannot replace a newly requested surface", async () => {
  let resolve!: (value: unknown) => void;
  const first = new Promise((done) => {
    resolve = done;
  });
  invoke
    .mockImplementationOnce(() => first)
    .mockImplementation(async (_, { item }) =>
      item ? bundle(item) : { ...manifest, items: [manifest.items[1]], selected: "r" },
    );
  await render(<WorkSurfaceWindow />);
  await expect.poll(() => invoke.mock.calls.length).toBe(1);
  events.get(opened)!(notice);
  await expect.element(page.getByRole("heading", { name: "试用记录" })).toBeVisible();
  resolve(manifest);
  await first;
  expect(invoke).toHaveBeenCalledTimes(3);
  expect(document.querySelector("iframe")).toBeNull();
});
