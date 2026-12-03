import { setImmediate } from "node:timers/promises";
import { beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "./applicationStore";
import type { Project } from "../../types/project";
import { AppResponseError } from "../../lib/errors";
const host = vi.hoisted(() => ({ list: vi.fn(), register: vi.fn(), rebind: vi.fn(), remove: vi.fn() }));
vi.mock("../../lib/desktop", () => ({ listProjects: host.list, registerProject: host.register, rebindProject: host.rebind, unregisterProject: host.remove }));
import { publishRegisteredProject, refreshRegisteredProjects, registerManagedProject, unregisterManagedProject, registryTaskKey } from "./projectRegistry";

function project(id: string, name = id): Project {
  return { id, name, sourcePath: `/projects/${id}`, sdablePath: `/projects/${id}/.sdable`, managementPath: `/managed/${id}`, gitStatus: "existing", available: true };
}
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (error: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
beforeEach(() => {
  vi.resetAllMocks();
  applicationStore.setState(applicationStore.getInitialState(), true);
});

test.each(["open", "register", "rebind", "remove"] as const)("%s receipt fences an old complete list but retains reconciliation for other Projects", async action => {
  const original = [project("A"), project("B")];
  applicationStore.setState({ projects: original });
  const old = deferred<Project[]>();
  const receipt = project("A", "receipt-A");
  const latest = [ ...(action === "remove" ? [] : [receipt]), project("B", "new-B") ];
  host.list.mockReturnValueOnce(old.promise).mockResolvedValueOnce(latest);
  host.register.mockResolvedValue(receipt);
  host.rebind.mockResolvedValue(receipt);
  host.remove.mockResolvedValue(undefined);
  const observed: string[][] = [];
  const stop = applicationStore.subscribe(data => observed.push(data.projects.map(value => value.name)));
  const reading = refreshRegisteredProjects();
  await vi.waitUntil(() => host.list.mock.calls.length === 1);
  if (action === "open") publishRegisteredProject(receipt);
  else if (action === "remove") await unregisterManagedProject("A");
  else await registerManagedProject(receipt.sourcePath, action === "rebind" ? "A" : null);
  expect(applicationStore.getState().projects.find(value => value.id === "A")).toEqual(action === "remove" ? undefined : receipt);
  old.resolve([project("A", "obsolete-A"), project("B", "old-B")]);
  await reading;
  expect(host.list).toHaveBeenCalledTimes(2);
  expect(applicationStore.getState().projects).toEqual(latest);
  expect(observed.flat()).not.toContain("obsolete-A");
  expect(applicationStore.getState().projectOperations.refresh).toMatchObject({ pending: false, error: null });
  stop();
});

test("failed full reconciliation retains a registration receipt and a later read recovers without resubmitting", async () => {
  const old = deferred<Project[]>();
  const receipt = project("A", "registered");
  const failure = new AppResponseError({ code: 50001, message: "Registry unavailable", data: null });
  host.list.mockReturnValueOnce(old.promise).mockRejectedValueOnce(failure).mockResolvedValueOnce([receipt, project("B")]);
  host.register.mockResolvedValue(receipt);
  const reading = refreshRegisteredProjects().catch(error => error);
  await vi.waitUntil(() => host.list.mock.calls.length === 1);
  expect(await registerManagedProject(receipt.sourcePath, null)).toBe(receipt);
  old.reject(new Error("obsolete read failed"));
  expect(await reading).toBe(failure);
  expect(applicationStore.getState().projects).toEqual([receipt]);
  expect(applicationStore.getState().projectOperations[registryTaskKey(receipt.sourcePath, null)]?.receipt).toBe(receipt);
  expect(applicationStore.getState().projectOperations.refresh?.error).toBe(failure);
  await refreshRegisteredProjects();
  expect(applicationStore.getState().projects).toEqual([receipt, project("B")]);
  expect(applicationStore.getState().projectOperations.refresh?.error).toBeNull();
  expect(host.register).toHaveBeenCalledTimes(1);
});

test("idle partial receipts update their own Project without starting a list or replaying an operation", async () => {
  host.remove.mockResolvedValue(undefined);
  publishRegisteredProject(project("A"));
  await unregisterManagedProject("A");
  await setImmediate();
  expect(applicationStore.getState().projects).toEqual([]);
  expect(host.list).not.toHaveBeenCalled();
  expect(host.remove).toHaveBeenCalledTimes(1);
});
