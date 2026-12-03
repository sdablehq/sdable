import { setImmediate } from "node:timers/promises";
import { beforeEach, expect, test, vi } from "vitest";
import { applicationStore } from "../../state/application/applicationStore";
import type { TiltStatus } from "../../types/runtime";
import { AppResponseError } from "../../lib/errors";
const host = vi.hoisted(() => ({ list: vi.fn(), check: vi.fn(), install: vi.fn(), uninstall: vi.fn() }));
vi.mock("../../lib/desktop", () => ({ listTilt: host.list, checkTilt: host.check, installTilt: host.install, uninstallTilt: host.uninstall }));
import { refreshTilt, operateTilt } from "./TiltComponentPanel";

function status(name: string, checked = false): TiltStatus {
  return { id: "tilt", name, checked, checks: [], sourceKind: "test", group: "base", installed: true, ready: true, updateAvailable: false, version: "1", inUse: false, cleanupPending: false };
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

test.each(["check", "install", "uninstall"] as const)("navigation consumes the in-flight %s result and never replaces it with an incomplete list", async kind => {
  const result = deferred<TiltStatus>();
  const completed = status("completed", true);
  host[kind].mockReturnValueOnce(result.promise);
  host.list.mockResolvedValue(status("incomplete list"));
  const operation = kind === "check" ? refreshTilt(true) : operateTilt(kind);
  await vi.waitUntil(() => host[kind].mock.calls.length === 1);
  const navigation = refreshTilt();
  const repeated = kind === "check" ? refreshTilt(true) : operateTilt(kind);
  await setImmediate();
  expect(applicationStore.getState().tilt.busy).toBe(kind);
  result.resolve(completed);
  await Promise.all([operation, navigation, repeated]);
  expect(host[kind]).toHaveBeenCalledTimes(1);
  expect(host.list).not.toHaveBeenCalled();
  expect(applicationStore.getState().tilt).toMatchObject({ status: completed, busy: null, error: null, readError: null });
});

test.each(["success", "failure"] as const)("an earlier list %s cannot overwrite a completed explicit check", async outcome => {
  const old = deferred<TiltStatus>();
  host.list.mockReturnValueOnce(old.promise);
  const latest = status("checked", true);
  host.check.mockResolvedValueOnce(latest);
  const reading = refreshTilt(); await vi.waitUntil(() => host.list.mock.calls.length === 1);
  await refreshTilt(true);
  if (outcome === "success") old.resolve(status("old")); else old.reject(new Error("old list failed"));
  await reading;
  expect(applicationStore.getState().tilt).toMatchObject({ status: latest, error: null, readError: null, historical: false });
});

test("a failed check retains its error through failed readback and a later explicit retry recovers", async () => {
  const previous = status("previous", true);
  applicationStore.setState(data => ({ tilt: { ...data.tilt, status: previous } }));
  const failedCheck = deferred<TiltStatus>();
  const failure = new AppResponseError({ code: 50001, message: "Tilt check failed", data: null });
  const readFailure = new AppResponseError({ code: 50001, message: "Tilt read failed", data: null });
  host.check.mockReturnValueOnce(failedCheck.promise).mockResolvedValueOnce(status("recovered", true));
  host.list.mockRejectedValueOnce(readFailure);
  const checking = refreshTilt(true); await vi.waitUntil(() => host.check.mock.calls.length === 1);
  const navigation = refreshTilt();
  failedCheck.reject(failure);
  await Promise.all([checking, navigation]);
  expect(applicationStore.getState().tilt).toMatchObject({ status: previous, busy: null, historical: true, error: failure, readError: readFailure });
  expect(host.check).toHaveBeenCalledTimes(1);
  await refreshTilt(true);
  expect(applicationStore.getState().tilt).toMatchObject({ status: status("recovered", true), busy: null, historical: false, error: null, readError: null });
});
