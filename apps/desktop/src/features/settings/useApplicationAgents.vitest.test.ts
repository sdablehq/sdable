import { beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "../../state/application/applicationStore";
import { runApplicationAgentOperation } from "../../state/application/agentOperations";
import { agentConfigurationFixture, agentMetadataEntryFixture, agentModelFixture, agentProbeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { AgentConfiguration, AgentMetadataCache } from "../../types/session";
const host = vi.hoisted(() => ({ configuration: vi.fn(), catalog: vi.fn() }));
vi.mock("../../lib/desktop", () => ({ getAgentConfiguration: host.configuration, getAgentCatalog: host.catalog }));
import { applyAgentCatalog, refreshAgentCatalog, refreshAgentConfiguration, selectAgentModels, setAgentConfiguration } from "./useApplicationAgents";
function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
function catalog(revision: string): AgentMetadataCache {
  return { configurationRevision: revision, definitions: [], modelDiscovery: { codex: { state: "ready", detail: null } }, entries: {
    codex: agentMetadataEntryFixture({ adapter: "codex", probe: agentProbeFixture({ id: "codex" }), models: [agentModelFixture({ id: revision, name: revision })] }),
  } };
}
beforeEach(() => {
  vi.resetAllMocks();
  applicationStore.setState(applicationStore.getInitialState(), true);
});
for (const owner of ["configuration", "catalog"] as const) {
  test.each(["success", "failure"] as const)(`${owner}: a refresh at physical %s settlement reads and publishes the newer facts`, async outcome => {
    applicationStore.setState({ agentConfiguration: agentConfigurationFixture({ revision: "fixed" }) });
    const value = (marker: string) => owner === "configuration"
      ? agentConfigurationFixture({ revision: "fixed", runtimeSelections: { codex: marker } })
      : { ...catalog(marker), configurationRevision: "fixed" };
    const first = deferred<ReturnType<typeof value>>(), next = deferred<ReturnType<typeof value>>();
    host[owner].mockReturnValueOnce(first.promise).mockReturnValueOnce(next.promise);
    const refresh = owner === "configuration" ? refreshAgentConfiguration : refreshAgentCatalog;
    const reading = refresh().catch(() => {});
    await vi.waitUntil(() => host[owner].mock.calls.length === 1);
    if (outcome === "success") first.resolve(value("old")); else first.reject(new Error("old read failed"));
    let updating: Promise<void> | undefined;
    queueMicrotask(() => { updating = refresh().catch(() => {}); });
    await vi.waitUntil(() => host[owner].mock.calls.length === 2);
    const calls = host[owner].mock.calls.length;
    next.resolve(value("new"));
    await reading; await updating;
    expect(calls).toBe(2);
    const data = applicationStore.getState();
    expect(owner === "configuration" ? data.agentConfiguration?.runtimeSelections.codex : selectAgentModels(data.agentCatalog).codex?.[0]?.id).toBe("new");
  });
}
test("a successful configuration receipt fences the old lookup and derives models only from its matching catalog", async () => {
  const old = deferred<AgentConfiguration>();
  host.configuration.mockReturnValueOnce(old.promise);
  host.catalog.mockResolvedValue(catalog("saved"));
  const reading = refreshAgentConfiguration();
  await vi.waitUntil(() => host.configuration.mock.calls.length === 1);
  setAgentConfiguration(agentConfigurationFixture({ revision: "saved" }));
  await refreshAgentCatalog();
  old.resolve(agentConfigurationFixture({ revision: "old" }));
  await reading;
  applyAgentCatalog(catalog("old"));
  const data = applicationStore.getState();
  expect(data.agentConfiguration?.revision).toBe("saved");
  expect(data.agentCatalog.configurationRevision).toBe("saved");
  expect(selectAgentModels(data.agentCatalog).codex?.map(model => model.id)).toEqual(["saved"]);
});
test.each(["success", "failure"])("a late %s for the previous runtime cannot replace the current model list or its status", async outcome => {
  const prior = deferred<AgentMetadataCache>();
  const current = catalog("app");
  const refresh = deferred<AgentMetadataCache>();
  host.catalog.mockReturnValueOnce(prior.promise).mockReturnValueOnce(refresh.promise);
  applicationStore.setState({
    agentConfiguration: agentConfigurationFixture({ revision: "cli", runtimeSelections: { codex: "codex-cli" } }),
    agentCatalog: catalog("cli"),
  });
  const reading = refreshAgentCatalog();
  await vi.waitUntil(() => host.catalog.mock.calls.length === 1);
  setAgentConfiguration(agentConfigurationFixture({ revision: "app", runtimeSelections: { codex: "codex-app" } }));
  const interim = applicationStore.getState().agentCatalog;
  expect(selectAgentModels(interim)).toEqual({});
  expect(interim.connectionLayers).toEqual([]);
  expect(interim.conversationAvailable?.codex).not.toBe(true);
  applyAgentCatalog(current);
  if (outcome === "success") prior.resolve(catalog("cli"));
  else prior.reject(new Error("previous runtime offline"));
  await vi.waitUntil(() => host.catalog.mock.calls.length === 2);
  const data = applicationStore.getState();
  refresh.resolve(current);
  await reading;
  expect(data.agentCatalog.configurationRevision).toBe("app");
  expect(selectAgentModels(data.agentCatalog).codex?.[0]?.id).toBe("app");
  expect(data.agentFeedback.catalogHistorical).toBe(false);
  expect(data.agentFeedback.catalogReadError).toBeNull();
});

test("catalog failure retains previous facts and a later read recovers the same selector", async () => {
  const original = catalog("one");
  applyAgentCatalog(original);
  host.catalog.mockRejectedValueOnce(new Error("catalog offline")).mockResolvedValueOnce(catalog("two"));
  await expect(refreshAgentCatalog()).rejects.toBeDefined();
  expect(applicationStore.getState().agentCatalog).toBe(original);
  expect(applicationStore.getState().agentFeedback.catalogHistorical).toBe(true);
  await refreshAgentCatalog();
  const data = applicationStore.getState();
  expect(data.agentFeedback.catalogReadError).toBeNull();
  expect(selectAgentModels(data.agentCatalog).codex?.[0]?.id).toBe("two");
});
test("Agent operations keep independent targets and old settlement cannot clear the other Agent's pending state", async () => {
  const first = deferred<string>();
  const second = deferred<string>();
  const command = vi.fn(() => first.promise);
  const a = runApplicationAgentOperation("codex", "installing", command);
  const b = runApplicationAgentOperation("claude", "login", () => second.promise);
  expect(await runApplicationAgentOperation("codex", "installing", command)).toBeNull();
  first.resolve("installed");
  expect(await a).toBe("installed");
  expect(applicationStore.getState().agentFeedback.operations).toEqual({ claude: "login" });
  second.resolve("authenticated");
  expect(await b).toBe("authenticated");
  expect(applicationStore.getState().agentFeedback.operations).toEqual({});
  expect(command).toHaveBeenCalledTimes(1);
});
test("connector directory lookup does not acquire the same Agent's authentication or connection admission", async () => {
  const directory = deferred<string>();
  const reading = runApplicationAgentOperation("codex", "checking", () => directory.promise);
  const connect = vi.fn(async () => "connected");
  expect(await runApplicationAgentOperation("codex", "connect", connect)).toBe("connected");
  expect(applicationStore.getState().agentFeedback.connectorChecks.codex).toBe(true);
  expect(applicationStore.getState().agentFeedback.operations.codex).toBeUndefined();
  directory.resolve("candidate");
  expect(await reading).toBe("candidate");
  expect(applicationStore.getState().agentFeedback.connectorChecks).toEqual({});
  expect(connect).toHaveBeenCalledTimes(1);
});
