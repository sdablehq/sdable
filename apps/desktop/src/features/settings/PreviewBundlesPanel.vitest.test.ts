import { beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "../../state/application/applicationStore";
import type { PreviewBundleStatus } from "../../types/runtime";
const host = vi.hoisted(() => ({ list: vi.fn(), install: vi.fn(), check: vi.fn() }));
vi.mock("../../lib/desktop", () => ({
  invoke: vi.fn(), listPreviewBundles: host.list, checkPreviewBundles: host.check,
  installPreviewBundle: host.install, retryPreviewBundleCleanup: vi.fn(), uninstallPreviewBundle: vi.fn(), upgradePreviewBundle: vi.fn(),
  listTilt: vi.fn(), checkTilt: vi.fn(), installTilt: vi.fn(), uninstallTilt: vi.fn(),
}));
import { operateBundle, readBundles } from "./PreviewBundlesPanel";

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(yes => { resolve = yes; });
  return { promise, resolve };
}
beforeEach(() => {
  vi.clearAllMocks();
  applicationStore.setState({ bundles: { items: [], operations: {}, loading: true, error: null, usageKnown: false, revision: 0 } });
});
test("independent Bundle operations publish their own pending result and repeated same-target submission joins", async () => {
  const web = deferred<unknown>();
  const tauri = deferred<unknown>();
  host.list.mockResolvedValue([]);
  host.install.mockImplementation(id => id === "web" ? web.promise : tauri.promise);
  const first = operateBundle("web", "install", () => host.install("web"));
  const duplicate = operateBundle("web", "install", () => host.install("web"));
  const other = operateBundle("tauri", "install", () => host.install("tauri"));
  expect(Object.keys(applicationStore.getState().bundles.operations).sort()).toEqual(["tauri", "web"]);
  await vi.waitUntil(() => host.install.mock.calls.length === 2);
  tauri.resolve({});
  await other;
  expect(Object.keys(applicationStore.getState().bundles.operations)).toEqual(["web"]);
  web.resolve({});
  await Promise.all([first, duplicate]);
  expect(applicationStore.getState().bundles.operations).toEqual({});
  expect(host.install).toHaveBeenCalledTimes(2);
});
test("a late explicit check cannot replace a newer Host catalog read", async () => {
  const old = deferred<PreviewBundleStatus[]>();
  const latest: PreviewBundleStatus[] = [];
  host.list.mockResolvedValue(latest);
  const observed: PreviewBundleStatus[][] = [];
  const stop = applicationStore.subscribe(data => { observed.push(data.bundles.items); });
  const check = operateBundle("all", "check", () => old.promise);
  await readBundles();
  const obsolete: PreviewBundleStatus[] = [{ id: "web", name: "obsolete check", group: "preview", sourceKind: "test", checks: [], checked: true,
    version: null, installed: false, inUse: false, cleanupPending: false, updateAvailable: false, ready: false, requirements: [] }];
  old.resolve(obsolete);
  await check;
  expect(applicationStore.getState().bundles.items).toBe(latest);
  expect(observed).not.toContain(obsolete);
  stop();
});
