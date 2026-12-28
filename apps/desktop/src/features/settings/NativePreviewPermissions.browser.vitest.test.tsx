import { act, createElement } from "react";
import { cleanup, render } from "vitest-browser-react/pure";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { applicationStore, type NativePermissions } from "../../state/application/applicationStore";
import { locales } from "../../i18n/locales";
const host = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("../../lib/desktop", async original => ({ ...await original<typeof import("../../lib/desktop")>(), invoke: host.invoke }));
vi.mock("../../lib/errorReporting", async original => ({ ...await original<typeof import("../../lib/errorReporting")>(), reportError: vi.fn() }));
import { NativePreviewPermissions, readNativePermissions } from "./NativePreviewPermissions";

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: unknown) => void;
  const promise = new Promise<T>((yes, no) => { resolve = yes; reject = no; });
  return { promise, resolve, reject };
}
const grants = (value: boolean): NativePermissions => ({ accessibility: value, screenRecording: value, checks: [] });
function mount() {
  return render(createElement(NativePreviewPermissions, { active: true, revision: 1, t: locales["zh-CN"] }));
}
beforeEach(() => {
  vi.resetAllMocks();
  vi.stubGlobal("__SDABLE_DESKTOP_CAPABILITIES__", { nativePermissionMode: "systemSettings" });
  applicationStore.setState({ nativePermissions: { value: null, historical: false, reading: false, requesting: false, error: null } });
});
afterEach(async () => {
  await cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});
test("unmount and reentry share the pending permission read and publish its successful result", async () => {
  const result = deferred<NativePermissions>();
  host.invoke.mockReturnValue(result.promise);
  const leave = await mount();
  await leave.unmount();
  const reentered = await mount();
  const during = applicationStore.getState().nativePermissions.reading;
  await act(async () => { result.resolve(grants(true)); });
  expect(during).toBe(true);
  expect(host.invoke).toHaveBeenCalledTimes(1);
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: grants(true), error: null, reading: false, historical: false });
  await reentered.unmount();
});
test("reentry retains a failed read diagnostic until an explicit retry succeeds", async () => {
  const result = deferred<NativePermissions>();
  host.invoke.mockReturnValueOnce(result.promise).mockResolvedValueOnce(grants(true));
  const leave = await mount();
  await leave.unmount();
  await mount();
  await act(async () => { result.reject(new Error("permission read failed after reentry")); });
  expect(host.invoke).toHaveBeenCalledTimes(1);
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: null, historical: true, reading: false });
  expect(applicationStore.getState().nativePermissions.error).not.toBeNull();
  await readNativePermissions();
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: grants(true), historical: false, error: null, reading: false });
});
test.each(["success", "failure"] as const)("an unobserved pending %s settles before cleanup and reentry reads new facts", async outcome => {
  const result = deferred<NativePermissions>();
  host.invoke.mockReturnValueOnce(result.promise).mockResolvedValueOnce(grants(false));
  const leave = await mount();
  await leave.unmount();
  expect(applicationStore.getState().nativePermissions.reading).toBe(true);
  await act(async () => {
    if (outcome === "success") result.resolve(grants(true));
    else result.reject(new Error("unobserved read failed"));
  });
  expect(applicationStore.getState().nativePermissions).toMatchObject({ historical: true, reading: false });
  expect(Boolean(applicationStore.getState().nativePermissions.error)).toBe(outcome === "failure");
  await act(async () => { window.dispatchEvent(new Event("focus")); });
  expect(host.invoke).toHaveBeenCalledTimes(1);
  await mount();
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: grants(false), historical: false, error: null, reading: false });
  expect(host.invoke.mock.calls.map(call => call[0])).toEqual(["get_native_preview_permissions", "get_native_preview_permissions"]);
});
test.each(["success", "failure"] as const)("focus updates during a pending %s coalesce into one reconciliation and never retry failure by themselves", async outcome => {
  const first = deferred<NativePermissions>();
  const second = deferred<NativePermissions>();
  host.invoke.mockReturnValueOnce(first.promise).mockReturnValueOnce(second.promise).mockResolvedValueOnce(grants(false));
  applicationStore.setState({ nativePermissions: { value: grants(true), historical: false, reading: false, requesting: false, error: null } });
  await mount();
  for (let i = 0; i < 5; i++) window.dispatchEvent(new Event("focus"));
  expect(host.invoke).toHaveBeenCalledTimes(1);
  await act(async () => {
    if (outcome === "success") first.resolve(grants(true));
    else first.reject(new Error("first permission read failed"));
  });
  expect(host.invoke).toHaveBeenCalledTimes(2);
  await act(async () => { second.reject(new Error("reconciliation failed")); });
  expect(host.invoke).toHaveBeenCalledTimes(2);
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: grants(true), historical: true, reading: false });
  expect(applicationStore.getState().nativePermissions.error).not.toBeNull();
  await act(async () => { window.dispatchEvent(new Event("focus")); });
  expect(host.invoke).toHaveBeenCalledTimes(3);
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: grants(false), historical: false, error: null });
});
test("unmounting all consumers discards queued focus reconciliation after the physical read settles", async () => {
  const result = deferred<NativePermissions>();
  host.invoke.mockReturnValueOnce(result.promise);
  const leave = await mount();
  window.dispatchEvent(new Event("focus"));
  await leave.unmount();
  await act(async () => { result.resolve(grants(true)); });
  expect(host.invoke).toHaveBeenCalledTimes(1);
  expect(applicationStore.getState().nativePermissions).toMatchObject({ value: grants(true), historical: true, reading: false });
});
test("ordinary consumers share reading and focus subscription until the final consumer leaves", async () => {
  const result = deferred<NativePermissions>();
  host.invoke.mockReturnValueOnce(result.promise).mockResolvedValueOnce(grants(false));
  const added = vi.spyOn(window, "addEventListener");
  const removed = vi.spyOn(window, "removeEventListener");
  const first = await mount();
  const second = await mount();
  expect(host.invoke).toHaveBeenCalledTimes(1);
  expect(added.mock.calls.filter(([name]) => name === "focus")).toHaveLength(1);
  await first.unmount();
  expect(removed.mock.calls.filter(([name]) => name === "focus")).toHaveLength(0);
  await act(async () => { result.resolve(grants(true)); });
  expect(applicationStore.getState().nativePermissions.historical).toBe(false);
  await act(async () => { window.dispatchEvent(new Event("focus")); });
  expect(host.invoke).toHaveBeenCalledTimes(2);
  expect(applicationStore.getState().nativePermissions.value).toEqual(grants(false));
  await second.unmount();
  expect(removed.mock.calls.filter(([name]) => name === "focus")).toHaveLength(1);
  expect(applicationStore.getState().nativePermissions.historical).toBe(true);
  expect(host.invoke.mock.calls.every(call => call[0] === "get_native_preview_permissions")).toBe(true);
});
test("subscribers share the ordinary permission read and an explicit fresh result fences the old response", async () => {
  const old = deferred<NativePermissions>();
  host.invoke.mockReturnValueOnce(old.promise).mockResolvedValueOnce(grants(true));
  const pending = readNativePermissions(false);
  expect(readNativePermissions(false)).toBe(pending);
  await vi.waitUntil(() => host.invoke.mock.calls.length === 1);
  await readNativePermissions();
  expect(applicationStore.getState().nativePermissions.value?.accessibility).toBe(true);
  old.resolve(grants(false));
  await pending;
  expect(applicationStore.getState().nativePermissions.value?.accessibility).toBe(true);
  expect(host.invoke.mock.calls.map(call => call[0])).toEqual(["get_native_preview_permissions", "get_native_preview_permissions"]);
});
test("failed permission reads preserve their diagnostic and recover only from a fresh Host result", async () => {
  host.invoke.mockResolvedValueOnce(grants(true)).mockRejectedValueOnce(new Error("permission read failed")).mockResolvedValueOnce(grants(false));
  await readNativePermissions();
  await readNativePermissions();
  const failed = applicationStore.getState().nativePermissions;
  expect(failed.historical).toBe(true);
  expect(failed.error).not.toBeNull();
  await readNativePermissions();
  const recovered = applicationStore.getState().nativePermissions;
  expect(recovered.error).toBeNull();
  expect(recovered.historical).toBe(false);
  expect(recovered.value?.accessibility).toBe(false);
});

test("window authorization does not request system permissions", async () => {
  vi.stubGlobal("__SDABLE_DESKTOP_CAPABILITIES__", { nativePermissionMode: "connection" });
  await mount();
  expect(document.body.textContent).toContain(locales["zh-CN"].nativePreviewConnectionDetail);
  expect(document.body.textContent).not.toContain(locales["zh-CN"].nativePreviewAccessibility);
  window.dispatchEvent(new Event("focus"));
  await Promise.resolve();
  expect(host.invoke).not.toHaveBeenCalled();
});
