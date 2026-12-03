import { beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "./applicationStore";
import { readBundleConfiguration, selectBundleConfiguration, type BundleConfigurationEnvelope } from "./bundleConfiguration";
const host = vi.hoisted(() => ({ read: vi.fn() }));
vi.mock("../../lib/desktop", () => ({ serviceBundleConfiguration: host.read }));
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function envelope(version: string): BundleConfigurationEnvelope {
  return { bundle: { id: "web", version, digest: `sha256:${version}` }, result: { schemaVersion: version } };
}
beforeEach(() => {
  vi.clearAllMocks();
  applicationStore.setState(applicationStore.getInitialState(), true);
});
test("schema consumers share one Host envelope with its full Bundle reference", async () => {
  const pending = deferred<BundleConfigurationEnvelope>();
  host.read.mockReturnValueOnce(pending.promise);
  const first = readBundleConfiguration("web", "schema");
  expect(readBundleConfiguration("web", "schema")).toBe(first);
  const value = envelope("1");
  pending.resolve(value);
  expect(await first).toBe(value);
  expect(await readBundleConfiguration("web", "schema")).toBe(value);
  expect(selectBundleConfiguration(applicationStore.getState(), "web", "schema")?.value).toBe(value);
  expect(host.read).toHaveBeenCalledTimes(1);
});
test("explicit retry bypasses a successful raw envelope cache and still shares the in-flight query", async () => {
  const malformed = envelope("malformed");
  const retry = deferred<BundleConfigurationEnvelope>();
  host.read.mockResolvedValueOnce(malformed).mockReturnValueOnce(retry.promise);
  expect(await readBundleConfiguration("web", "schema")).toBe(malformed);
  const first = readBundleConfiguration("web", "schema", true);
  expect(readBundleConfiguration("web", "schema", true)).toBe(first);
  expect(readBundleConfiguration("web", "schema")).toBe(first);
  const repaired = envelope("2"); retry.resolve(repaired);
  expect(await first).toBe(repaired);
  expect(host.read).toHaveBeenCalledTimes(2);
});
for (const outcome of ["success", "failure"] as const) test(`old installation ${outcome} settles only through the new Bundle observation`, async () => {
  const old = deferred<BundleConfigurationEnvelope>();
  const latest = envelope("2");
  host.read.mockReturnValueOnce(old.promise).mockResolvedValueOnce(latest);
  const read = readBundleConfiguration("web", "templates");
  await vi.waitUntil(() => host.read.mock.calls.length === 1);
  applicationStore.setState(data => ({ bundles: { ...data.bundles, revision: data.bundles.revision + 1 } }));
  expect(selectBundleConfiguration(applicationStore.getState(), "web", "templates")).toBeNull();
  if (outcome === "success") old.resolve(envelope("1")); else old.reject(new Error("old install read failed"));
  expect(await read).toBe(latest);
  expect(selectBundleConfiguration(applicationStore.getState(), "web", "templates")?.value).toBe(latest);
  expect(host.read).toHaveBeenCalledTimes(2);
});
