import { cleanup, renderHook, type RenderHookResult } from "vitest-browser-react/pure";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "../../state/application/applicationStore";
import { selectionForTrigger, type IntentProjection, type IntentConfigurationInput } from "../../types/agentIntent";
import { AppResponseError, errorPresentation } from "../../lib/errors";

const host = vi.hoisted(() => ({ read: vi.fn(), save: vi.fn() }));
vi.mock("@tauri-apps/api/core", async original => ({ ...await original<typeof import("@tauri-apps/api/core")>(), invoke: (command: string, args?: unknown) => {
  if (command === "get_agent_intents") return host.read();
  if (command === "save_agent_intents") return host.save(args);
  throw new Error(`Unexpected command: ${command}`);
} }));
import { readConfiguredAgentIntents, saveConfiguredAgentIntents, selectSavedAgentIntents, useAgentIntents } from "./useAgentIntents";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const input: IntentConfigurationInput = { defaultSelections: [], intents: {}, subagentModelPreference: "balanced" };
function projection(revision: string): IntentProjection {
  return { configuration: { contentRevision: 1, revision, defaultSelections: [], intents: {}, subagentModelPreference: input.subagentModelPreference }, defaultStatuses: [], intentStatuses: {}, resolutions: {} as IntentProjection["resolutions"], permissionModes: {}, triggerIntents: {} as IntentProjection["triggerIntents"], retiredPromptFile: false, connectionError: null };
}
beforeEach(() => {
  vi.clearAllMocks();
  applicationStore.setState({ intents: { projection: null, error: null, readError: null, saving: false } });
});
let view: RenderHookResult<ReturnType<typeof useAgentIntents>, unknown> | undefined;
afterEach(async () => { await cleanup(); view = undefined; });
async function render(catalog: unknown) {
  if (view) await view.rerender(catalog);
  else view = await renderHook(
    currentCatalog => useAgentIntents(true, currentCatalog, "Could not read Agent intents"),
    { initialProps: catalog },
  );
  return view.result.current;
}

test("shared readers keep the saved configuration when an earlier Host read arrives late", async () => {
  const old = deferred<IntentProjection>();
  const saved = projection("saved");
  host.read.mockReturnValueOnce(old.promise);
  host.save.mockResolvedValueOnce(saved);
  const observed: string[] = [];
  const stop = applicationStore.subscribe(data => {
    const state = selectSavedAgentIntents(data);
    if (state.projection) observed.push(state.projection.configuration.revision!);
  });
  const first = readConfiguredAgentIntents();
  expect(readConfiguredAgentIntents()).toBe(first);
  await vi.waitUntil(() => host.read.mock.calls.length === 1);
  await saveConfiguredAgentIntents("original", input);
  old.resolve(projection("old"));
  await first;
  expect(host.read).toHaveBeenCalledTimes(1);
  expect(selectSavedAgentIntents(applicationStore.getState()).projection).toBe(saved);
  expect(observed).not.toContain("old");
  stop();
});

test("failed save retains prior facts and a pending save is not submitted twice", async () => {
  const original = projection("original");
  applicationStore.setState({ intents: { projection: original, error: null, readError: null, saving: false } });
  const pending = deferred<IntentProjection>();
  host.save.mockReturnValueOnce(pending.promise);
  const result = saveConfiguredAgentIntents("original", input);
  expect(await saveConfiguredAgentIntents("original", input)).toBeNull();
  await vi.waitUntil(() => host.save.mock.calls.length === 1);
  pending.reject(new Error("Host save refused"));
  expect(await result).toBeNull();
  const failed = selectSavedAgentIntents(applicationStore.getState());
  expect(failed.projection).toBe(original);
  expect(failed.error).not.toBeNull();
  expect(failed.saving).toBe(false);
  const recovered = projection("recovered");
  host.save.mockResolvedValueOnce(recovered);
  expect(await saveConfiguredAgentIntents("original", input)).toBe(recovered);
  expect(selectSavedAgentIntents(applicationStore.getState()).error).toBeNull();
  expect(host.save).toHaveBeenCalledTimes(2);
});

test.each(["success", "failure"] as const)("catalog changes during a %s save are reconciled once after settlement", async outcome => {
  const before = projection("before");
  const saved = projection("saved");
  const refreshed = projection(outcome === "success" ? "saved" : "before");
  const selection = { agent: "codex", model: "new-model", reasoningEffort: null, serviceTier: null, managedExecutionPermission: "requestApproval" as const, runtimeFingerprint: { agent: "codex", runtime: "current-runtime" } };
  refreshed.resolutions.draft = { intent: "draft", revision: 1, selection, failures: [] };
  refreshed.triggerIntents.refinePlan = "draft";
  host.read.mockResolvedValueOnce(before).mockResolvedValueOnce(refreshed);
  const pending = deferred<IntentProjection>();
  host.save.mockReturnValueOnce(pending.promise);
  await render({});
  const saving = saveConfiguredAgentIntents("before", input);
  await view!.act(async () => {});
  await render({});
  const finalCatalog = {};
  await render(finalCatalog);
  await view!.act(async () => {});
  expect(host.read).toHaveBeenCalledTimes(1);
  const failure = new AppResponseError({ code: 50001, message: "Save refused", data: null });
  if (outcome === "success") pending.resolve(saved); else pending.reject(failure);
  expect(await saving).toBe(outcome === "success" ? saved : null);
  await render(finalCatalog);
  expect(host.read).toHaveBeenCalledTimes(2);
  expect(host.save).toHaveBeenCalledTimes(1);
  expect(selectionForTrigger((await render(finalCatalog)).projection, "refinePlan")).toEqual(selection);
  expect(applicationStore.getState().intents.saving).toBe(false);
  expect((await render(finalCatalog)).error).toBe(outcome === "success" ? null : failure);
});

test.each(["success", "failure"] as const)("a failed save remains the primary error after a %s reconciliation", async outcome => {
  const before = projection("before"), refreshed = projection("before");
  const saveResponse = { code: 50001, message: "Save refused", data: { errorId: `intents-save-${outcome}` } };
  const readResponse = { code: 50001, message: "Read offline", data: { errorId: `intents-read-${outcome}` } };
  const pending = deferred<typeof saveResponse>();
  host.read.mockResolvedValueOnce(before);
  if (outcome === "success") host.read.mockResolvedValueOnce(refreshed);
  else host.read.mockResolvedValueOnce(readResponse);
  host.save.mockReturnValueOnce(pending.promise);
  const catalog = {};
  await render(catalog);
  const saving = saveConfiguredAgentIntents("before", input);
  await view!.act(async () => {});
  const reading = readConfiguredAgentIntents(true);
  const failures: AppResponseError[] = [];
  const stop = applicationStore.subscribe(data => {
    if (data.intents.error instanceof AppResponseError) failures.push(data.intents.error);
  });
  pending.resolve(saveResponse);
  expect(await saving).toBeNull();
  await reading;
  stop();
  const primary = failures[0];
  expect(primary).toBeInstanceOf(AppResponseError);
  const state = await render(catalog);
  expect(state.error).toBe(primary);
  expect(applicationStore.getState().intents.error).toBe(primary);
  expect(applicationStore.getState().intents.readError).toEqual(outcome === "success" ? null : expect.any(AppResponseError));
  expect(state.projection).toBe(outcome === "success" ? refreshed : before);
  const display = errorPresentation(state.error, "fallback");
  expect(display.errorId).toBe(saveResponse.data.errorId);
  expect(display.handlingErrors).toEqual(outcome === "success" ? [] : [expect.objectContaining({ errorId: readResponse.data.errorId, message: readResponse.message })]);
  host.read.mockResolvedValueOnce(refreshed);
  await state.refresh();
  expect((await render(catalog)).error).toBe(primary);
  expect(applicationStore.getState().intents.readError).toBeNull();
  expect((await render(catalog)).projection).toBe(refreshed);
  const retry = deferred<IntentProjection>();
  host.save.mockReturnValueOnce(retry.promise);
  const resaving = saveConfiguredAgentIntents("before", input);
  expect((await render(catalog)).error).toBeNull();
  retry.resolve(projection("saved"));
  expect(await resaving).not.toBeNull();
  expect((await render(catalog)).error).toBeNull();
  expect(host.save).toHaveBeenCalledTimes(2);
  expect(host.save).toHaveBeenLastCalledWith({ expectedRevision: "before", configuration: input });
});

test("starting a save retains an unresolved read failure until its complete receipt replaces the read", async () => {
  const before = projection("before"), saved = projection("saved");
  const readFailure = new AppResponseError({ code: 50001, message: "Read unavailable", data: { errorId: "intents-read-before-save" } });
  host.read.mockResolvedValueOnce(before).mockRejectedValueOnce(readFailure);
  const catalog = {};
  await render(catalog);
  await readConfiguredAgentIntents(true);
  const pending = deferred<IntentProjection>();
  host.save.mockReturnValueOnce(pending.promise);
  const saving = saveConfiguredAgentIntents("before", input);
  expect((await render(catalog)).error).toBe(readFailure);
  expect(applicationStore.getState().intents.error).toBeNull();
  pending.resolve(saved);
  expect(await saving).toBe(saved);
  expect(await render(catalog)).toMatchObject({ projection: saved, error: null, saving: false });
  expect(applicationStore.getState().intents.readError).toBeNull();
});

test("failed post-save reconciliation preserves the successful receipt and retries only the read", async () => {
  const before = projection("before"), saved = projection("saved"), recovered = projection("saved");
  const failure = new AppResponseError({ code: 50001, message: "Read offline", data: null });
  host.read.mockResolvedValueOnce(before).mockRejectedValueOnce(failure).mockResolvedValueOnce(recovered);
  const pending = deferred<IntentProjection>();
  host.save.mockReturnValueOnce(pending.promise);
  await render({});
  const saving = saveConfiguredAgentIntents("before", input);
  await view!.act(async () => {});
  const catalog = {};
  await render(catalog);
  pending.resolve(saved);
  expect(await saving).toBe(saved);
  await view!.act(async () => {});
  const state = await render(catalog);
  expect(state.projection).toBe(saved);
  expect(state.error).toBe(failure);
  await state.refresh();
  expect((await render(catalog)).projection).toBe(recovered);
  expect((await render(catalog)).error).toBeNull();
  expect(host.save).toHaveBeenCalledTimes(1);
});
