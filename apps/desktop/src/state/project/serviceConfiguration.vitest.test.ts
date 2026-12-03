import { beforeEach, describe, expect, it, vi } from "vitest";
import { createProjectStore } from "./projectStore";
import { readServiceCatalog, readRuntimeTargets, readWorkspaceConfiguration, readServiceSelection, readServiceReadiness, saveServiceConfiguration, saveRuntimeTargets, saveWorkspaceConfiguration, saveServiceSelection, removeServiceConfiguration } from "./serviceConfiguration";
import type { ProjectServiceDefinition, ChangeRuntimeSelection } from "../../types/runtime";
import * as host from "../../lib/desktop";
import { AppResponseError } from "../../lib/errors";
import { applicationStore } from "../application/applicationStore";
import { readBundleConfiguration } from "../application/bundleConfiguration";
import { admitServiceConfigurationDescriptor } from "../../features/settings/serviceConfigurationDescriptor";

vi.mock("../../lib/desktop", () => ({
  listProjectServices: vi.fn(), getProjectRuntimeTargets: vi.fn(), getWorkspacePreparation: vi.fn(),
  getChangeRuntimeSelection: vi.fn(), getProjectServiceReadiness: vi.fn(), createProjectService: vi.fn(),
  updateProjectService: vi.fn(), setProjectRuntimeTargets: vi.fn(), setWorkspacePreparation: vi.fn(),
  setChangeRuntimeSelection: vi.fn(), deleteProjectService: vi.fn(), disconnectProjectServiceDependency: vi.fn(),
  inspectTauriPreviewIntegration: vi.fn(), applyTauriPreviewIntegration: vi.fn(), serviceBundleConfiguration: vi.fn(),
}));
const service = (id: string, revision: number): ProjectServiceDefinition => ({ id, revision, formatVersion: 1, name: id, bundle: { id: "web", version: "1", digest: "digest" }, configuration: {}, dependsOnServiceIds: [], presentation: "embeddedWeb", timeoutSeconds: 20 });
const selection = (projectId: string, changeId: string, revision: number): ChangeRuntimeSelection => ({ projectId, changeId, revision, inheritProjectDefaults: false, selectedServiceIds: ["service"], updatedAtMs: 0 });
const input = { name: "service", bundleId: "web", configuration: { command: "run" } };
function deferred<T>() { let resolve!: (value: T) => void; let reject!: (error: unknown) => void; const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; }); return { promise, resolve, reject }; }
beforeEach(() => vi.resetAllMocks());

describe("F1–F3 project configuration publication", () => {
  it("explicit schema retry reads Host again after descriptor admission rejects a cached envelope", async () => {
    applicationStore.setState(applicationStore.getInitialState(), true);
    const bundle = { id: "web", version: "2", digest: "digest" };
    const descriptor = {
      schemaVersion: 1,
      schema: { $schema: "http://json-schema.org/draft-07/schema#", type: "object", properties: { name: { type: "string" } } },
      uiSchema: { type: "VerticalLayout", elements: [{ type: "Control", scope: "#/properties/name" }] },
      translations: { "zh-CN": {}, "en-US": {} },
    };
    vi.mocked(host.serviceBundleConfiguration).mockResolvedValueOnce({ bundle, result: { editorProtocolVersion: 2, html: "retired" } }).mockResolvedValueOnce({ bundle, result: descriptor });
    const initial = await readBundleConfiguration("web", "schema");
    expect(() => admitServiceConfigurationDescriptor(initial.result)).toThrow();
    const recovered = await readBundleConfiguration("web", "schema", true);
    expect(admitServiceConfigurationDescriptor(recovered.result)).toBe(descriptor);
    expect(host.serviceBundleConfiguration).toHaveBeenCalledTimes(2);
  });

  it("coalesces readers, retains an in-flight invalidation and publishes only its new result", async () => {
    const scope = createProjectStore("A");
    const first = deferred<ProjectServiceDefinition[]>();
    const second = deferred<ProjectServiceDefinition[]>();
    vi.mocked(host.listProjectServices).mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise);
    const pending = readServiceCatalog(scope, 1);
    expect(readServiceCatalog(scope, 1)).toBe(pending);
    await vi.waitUntil(() => vi.mocked(host.listProjectServices).mock.calls.length === 1);
    expect(host.listProjectServices).toHaveBeenCalledTimes(1);
    readServiceCatalog(scope, 2);
    first.resolve([service("old", 1)]);
    await vi.waitUntil(() => vi.mocked(host.listProjectServices).mock.calls.length === 2);
    expect(scope.store.getState().configuration.services.value).toBeNull();
    second.resolve([service("new", 2)]);
    await pending;
    expect(scope.store.getState().configuration.services.value?.[0]?.id).toBe("new");
    expect(host.listProjectServices).toHaveBeenCalledTimes(2);
    expect(scope.canRelease()).toBe(true);
  });

  it.each(["success", "failure"])("retains a create receipt when an earlier list settles with %s", async outcome => {
    const scope = createProjectStore("A");
    const stale = deferred<ProjectServiceDefinition[]>();
    vi.mocked(host.listProjectServices).mockReturnValue(stale.promise);
    const list = readServiceCatalog(scope);
    await vi.waitUntil(() => vi.mocked(host.listProjectServices).mock.calls.length === 1);
    const saved = service("created", 1);
    vi.mocked(host.createProjectService).mockResolvedValue(saved);
    await saveServiceConfiguration(scope, input);
    if (outcome === "success") stale.resolve([]); else stale.reject(new Error("old list failed"));
    await list;
    expect(scope.store.getState().configuration.services).toMatchObject({ value: [saved], error: null, loaded: true });
    vi.mocked(host.updateProjectService).mockResolvedValue(service("created", 2));
    await saveServiceConfiguration(scope, input, { id: saved.id, revision: saved.revision });
    expect(host.createProjectService).toHaveBeenCalledTimes(1);
    expect(host.updateProjectService).toHaveBeenCalledWith("A", "created", input, 1);
  });

  it("separates a successful save from subsequent refresh failure and recovers without discarding facts", async () => {
    const scope = createProjectStore("A");
    vi.mocked(host.createProjectService).mockResolvedValue(service("created", 1));
    await saveServiceConfiguration(scope, input);
    const failure = { code: 30501, message: "read failed" };
    vi.mocked(host.listProjectServices).mockRejectedValue(failure);
    await readServiceCatalog(scope, 1, true);
    expect(scope.store.getState().configuration.services).toMatchObject({ value: [service("created", 1)], error: failure });
    expect(scope.store.getState().configuration.operations["service:create"]).toMatchObject({ pending: false, error: null });
    vi.mocked(host.listProjectServices).mockResolvedValue([service("created", 2)]);
    await readServiceCatalog(scope, 2);
    expect(scope.store.getState().configuration.services).toMatchObject({ value: [service("created", 2)], error: null });
  });

  it.each(["transport", "Host unconfirmed"])("shares a pending create and never resends an unknown %s outcome", async source => {
    const scope = createProjectStore("A");
    const creation = deferred<ProjectServiceDefinition>();
    vi.mocked(host.createProjectService).mockReturnValue(creation.promise);
    const first = saveServiceConfiguration(scope, input);
    expect(saveServiceConfiguration(scope, input)).toBe(first);
    const failure = source === "transport" ? new Error("transport disconnected") : new AppResponseError({ code: 90801, message: "Host work panicked", data: { context: { executionOutcome: "unconfirmed" } } });
    creation.reject(failure);
    await expect(first).rejects.toBe(failure);
    await expect(saveServiceConfiguration(scope, input)).rejects.toBe(failure);
    expect(host.createProjectService).toHaveBeenCalledTimes(1);
    expect(scope.canRelease()).toBe(false);
    expect(scope.store.getState().configuration.operations["service:create"]).toMatchObject({ uncertain: true, pending: false, error: failure });
  });

  it("allows retry after an explicit save rejection and retains the original input", async () => {
    const scope = createProjectStore("A");
    const failure = { code: 30501, message: "invalid configuration", data: null };
    vi.mocked(host.createProjectService).mockRejectedValueOnce(failure).mockResolvedValueOnce(service("created", 1));
    await expect(saveServiceConfiguration(scope, input)).rejects.toBe(failure);
    await saveServiceConfiguration(scope, input);
    expect(host.createProjectService).toHaveBeenNthCalledWith(2, "A", input);
  });

  it("retains input and permits an explicit retry after Host did not admit the create", async () => {
    const scope = createProjectStore("A");
    const refusal = { kind: "notAdmitted", reason: "applicationClosing" };
    vi.mocked(host.createProjectService).mockRejectedValueOnce(refusal).mockResolvedValueOnce(service("created", 1));
    await expect(saveServiceConfiguration(scope, input)).rejects.toBe(refusal);
    expect(scope.canRelease()).toBe(true);
    await saveServiceConfiguration(scope, input);
    expect(host.createProjectService).toHaveBeenNthCalledWith(2, "A", input);
  });

  it.each(["success", "failure"])("settles old-project %s only in the original P", async outcome => {
    const a = createProjectStore("A"); const b = createProjectStore("B");
    const old = deferred<ProjectServiceDefinition[]>();
    vi.mocked(host.listProjectServices).mockImplementation(project => project === "A" ? old.promise : Promise.resolve([service("B-service", 3)]));
    const pending = readServiceCatalog(a);
    await readServiceCatalog(b);
    if (outcome === "success") old.resolve([service("A-service", 1)]); else old.reject(new Error("A unavailable"));
    await pending;
    expect(b.store.getState().configuration.services).toMatchObject({ value: [service("B-service", 3)], error: null });
    expect(a.store.getState().configuration.services.error === null).toBe(outcome === "success");
  });

  it.each(["success", "failure"])("settles an old Project save %s without changing the new Project's feedback", async outcome => {
    const a = createProjectStore("A"); const b = createProjectStore("B");
    const old = deferred<{ command: string }>();
    vi.mocked(host.setWorkspacePreparation).mockImplementation(project => project === "A" ? old.promise : Promise.resolve({ command: "B command" }));
    const pending = saveWorkspaceConfiguration(a, "A command");
    const settled = pending.catch(error => error);
    await saveWorkspaceConfiguration(b, "B command");
    if (outcome === "success") old.resolve({ command: "A command" }); else old.reject({ code: 30501, message: "A rejected", data: null });
    await settled;
    expect(b.store.getState().configuration.workspace).toMatchObject({ value: { command: "B command" }, error: null });
    expect(b.store.getState().configuration.operations.workspace).toMatchObject({ pending: false, error: null });
    expect(a.store.getState().configuration.operations.workspace?.error === null).toBe(outcome === "success");
  });

  it("keeps independent Change writes independent when one fails late", async () => {
    const scope = createProjectStore("P");
    const old = deferred<ChangeRuntimeSelection>();
    vi.mocked(host.setChangeRuntimeSelection).mockImplementation((_p, id) => id === "A" ? old.promise : Promise.resolve(selection("P", "B", 4)));
    const pending = saveServiceSelection(scope, "A", ["service"], 1).catch(error => error);
    await saveServiceSelection(scope, "B", ["service"], 3);
    old.reject({ code: 30501, message: "A revision conflict", data: null }); await pending;
    expect(scope.store.getState().configuration.selections.B?.value?.revision).toBe(4);
    expect(scope.store.getState().configuration.operations["selection:B"]).toMatchObject({ pending: false, error: null });
    expect(scope.store.getState().configuration.operations["selection:A"]?.error).not.toBeNull();
  });

  it("keeps complete Change selection identities and distinguishes a successful null read", async () => {
    const scope = createProjectStore("P");
    const old = deferred<ChangeRuntimeSelection | null>();
    vi.mocked(host.getChangeRuntimeSelection).mockImplementation((_p, id) => id === "A" ? old.promise : Promise.resolve(null));
    const pending = readServiceSelection(scope, "A");
    expect(readServiceSelection(scope, "A")).toBe(pending);
    await readServiceSelection(scope, "B");
    vi.mocked(host.setChangeRuntimeSelection).mockResolvedValue(selection("P", "A", 2));
    await saveServiceSelection(scope, "A", ["service"], 1);
    old.resolve(selection("P", "A", 1)); await pending;
    expect(scope.store.getState().configuration.selections.A?.value?.revision).toBe(2);
    expect(scope.store.getState().configuration.selections.B).toMatchObject({ value: null, loaded: true, error: null });
  });

  it("keeps target and workspace receipts through older reads and releases frontend requests", async () => {
    const scope = createProjectStore("P");
    const targets = deferred<string[]>();
    const workspace = deferred<{ command: string }>();
    vi.mocked(host.getProjectRuntimeTargets).mockReturnValue(targets.promise);
    vi.mocked(host.getWorkspacePreparation).mockReturnValue(workspace.promise);
    const reads = [readRuntimeTargets(scope), readWorkspaceConfiguration(scope)];
    await vi.waitUntil(() => vi.mocked(host.getProjectRuntimeTargets).mock.calls.length === 1 && vi.mocked(host.getWorkspacePreparation).mock.calls.length === 1); expect(scope.canRelease()).toBe(false);
    vi.mocked(host.setProjectRuntimeTargets).mockResolvedValue(["saved"]);
    vi.mocked(host.setWorkspacePreparation).mockResolvedValue({ command: "saved command" });
    await saveRuntimeTargets(scope, ["saved"]);
    await saveWorkspaceConfiguration(scope, "saved command");
    targets.resolve([]); workspace.reject(new Error("stale error"));
    await Promise.all(reads);
    expect(scope.store.getState().configuration.targets).toMatchObject({ value: ["saved"], error: null });
    expect(scope.store.getState().configuration.workspace).toMatchObject({ value: { command: "saved command" }, error: null });
    expect(scope.canRelease()).toBe(true);
  });

  it("does not resurrect a deleted service from an earlier list and scopes readiness to the actual Host query", async () => {
    const scope = createProjectStore("P");
    const old = deferred<ProjectServiceDefinition[]>();
    vi.mocked(host.listProjectServices).mockReturnValue(old.promise);
    const pending = readServiceCatalog(scope); await vi.waitUntil(() => vi.mocked(host.listProjectServices).mock.calls.length === 1);
    vi.mocked(host.deleteProjectService).mockResolvedValue([]);
    await removeServiceConfiguration(scope, "deleted");
    old.resolve([service("deleted", 1)]); await pending;
    expect(scope.store.getState().configuration.services.value).toEqual([]);
    vi.mocked(host.getProjectServiceReadiness).mockResolvedValue([{ serviceId: "service", ready: true, checks: [] }]);
    const readiness = readServiceReadiness(scope);
    expect(readServiceReadiness(scope)).toBe(readiness);
    await readiness;
    expect(host.getProjectServiceReadiness).toHaveBeenCalledWith("P");
    expect(host.getProjectServiceReadiness).toHaveBeenCalledTimes(1);
  });
});
