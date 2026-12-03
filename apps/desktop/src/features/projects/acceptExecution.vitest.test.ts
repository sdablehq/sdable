import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { createProjectStore } from "../../state/project/projectStore";
import { beginChangeOperation, clearChangeOperation, finishChangeOperation } from "../../state/project/projectOperations";
import { projectProjectionFixture } from "../../../../../quality/fixtures/data/project-projection";
import { acceptPreflightFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ActionExecution } from "../../types/action";
import type { AcceptObservation } from "../../types/acceptObservation";
import { executeQualifiedAccept } from "./acceptExecution";
import { useAcceptObservations } from "./useAcceptObservations";

const host = vi.hoisted(() => ({ accept: vi.fn(), read: vi.fn(), projection: vi.fn() }));
vi.mock("../../lib/desktop", () => ({
  acceptChange: host.accept, recoverAccept: host.accept, forceAcceptClosure: host.accept,
  preflightAccept: vi.fn(), getProjectProjection: host.projection, getAcceptProgress: host.read,
  readChangeProjection: vi.fn(),
}));
vi.mock("../../lib/errorReporting", () => ({ reportError: vi.fn() }));
vi.mock("../../state/project/useProjectStore", () => ({ useProjectScope: () => scope }));

let scope = createProjectStore("project");
beforeEach(() => {
  vi.useFakeTimers();
  scope = createProjectStore("project");
  vi.resetAllMocks();
  host.projection.mockResolvedValue(projectProjectionFixture({ projectId: "project", revision: 2 }));
  host.read.mockResolvedValue(null);
});
afterEach(() => { vi.useRealTimers(); });

function expectSettledAndReclaimed() {
  expect(scope.hasChangeDemand("change")).toBe(false);
  expect(scope.store.getState().details).toEqual({});
  expect(scope.canRelease()).toBe(true);
}

function harness() {
  let owner!: ReturnType<typeof useAcceptObservations>;
  function Consumer() { owner = useAcceptObservations("project", false); return null; }
  renderToStaticMarkup(createElement(Consumer));
  const target = { projectId: "project", id: "change", revision: 1 };
  const preflight = acceptPreflightFixture({ projectId: "project", changeId: "change", revision: 1,
    eligible: true, operation: "accept", acceptanceBasis: "basis" });
  return { owner, run: () => executeQualifiedAccept(target, preflight, "changed", null,
    owner.applyAcceptObservation, owner.observePendingAccept, undefined, owner.captureAcceptRequest) };
}

function observation(commandId: string, done: boolean): AcceptObservation {
  return { requestCommandId: commandId, observationRevision: 1, closingState: "notClosing",
    closingObservation: null, actionExecution: null,
    progress: { projectId: "project", changeId: "change", commandId, revision: 1, done, failed: false, failure: null, steps: [] } };
}

test("capability changes retire a visible action without releasing its unfinished request", () => {
  expect(beginChangeOperation(scope, "change", "resume")).toBe(true);
  clearChangeOperation(scope, "change", "resume");
  expect(scope.canRelease()).toBe(false);
  expect(beginChangeOperation(scope, "change", "resume")).toBe(false);
  expect(beginChangeOperation(scope, "change", "stop")).toBe(true);
  finishChangeOperation(scope, "change", "resume");
  expect(scope.store.getState().operations.changes.change).toBe("stop");
  expect(scope.canRelease()).toBe(false);
  finishChangeOperation(scope, "change", "stop");
  expect(scope.canRelease()).toBe(true);
});

test("an explicitly unadmitted Accept releases the original scope without querying or repeating a write", async () => {
  const refusal = { kind: "notAdmitted", reason: "applicationClosing" };
  host.accept.mockRejectedValue(refusal);
  await expect(harness().run()).rejects.toBe(refusal);
  expectSettledAndReclaimed();
  expect(host.accept).toHaveBeenCalledTimes(1);
  expect(host.read).not.toHaveBeenCalled();
});

test("unknown Accept retains its exact command until a terminal readback releases it once", async () => {
  host.accept.mockRejectedValue(new Error("transport disconnected"));
  const { owner, run } = harness();
  await run();
  const commandId = host.accept.mock.calls[0]![5] as string;
  expect(scope.canRelease()).toBe(false);
  expect(host.read).toHaveBeenCalledWith("project", "change", commandId);
  await run();
  expect(host.accept).toHaveBeenCalledTimes(1);
  await owner.refreshPendingAccept({ projectId: "project", changeId: "change", commandId, diagnostic: null });
  expect(host.read).toHaveBeenLastCalledWith("project", "change", commandId);
  const result = observation(commandId, true);
  owner.applyAcceptObservation(result, commandId);
  owner.applyAcceptObservation(result, commandId);
  expectSettledAndReclaimed();
  expect(host.accept).toHaveBeenCalledTimes(1);
});

test("successful Accept settles its held scope without rereading the project workspace", async () => {
  host.accept.mockImplementation(async (...args) => observation(args[5] as string, true));
  await harness().run();
  expectSettledAndReclaimed();
  expect(host.accept).toHaveBeenCalledTimes(1);
  expect(host.projection).not.toHaveBeenCalled();
});

test("closed cleanup retains the original request until overall completion", async () => {
  host.accept.mockRejectedValue(new Error("transport disconnected"));
  const { owner, run } = harness();
  await run();
  const commandId = host.accept.mock.calls[0]![5] as string;
  owner.applyAcceptObservation({ ...observation(commandId, false), closingState: "closed" }, commandId);
  expect(scope.canRelease()).toBe(false);
  owner.applyAcceptObservation({ ...observation(commandId, true), closingState: "closed", observationRevision: 2 }, commandId);
  expectSettledAndReclaimed();
});

test("awaiting decision settles the pending request and permits a later request", async () => {
  host.accept.mockRejectedValue(new Error("transport disconnected"));
  const { owner, run } = harness();
  await run();
  const commandId = host.accept.mock.calls[0]![5] as string;
  expect(scope.canRelease()).toBe(false);
  owner.applyAcceptObservation({ ...observation(commandId, false), closingState: "awaitingDecision" }, commandId);
  expect(scope.hasChangeDemand("change")).toBe(false);
  const release = owner.captureAcceptRequest({ projectId: "project", changeId: "change", commandId: "recovery", diagnostic: null });
  expect(scope.hasChangeDemand("change")).toBe(true);
  release?.();
  expectSettledAndReclaimed();
});

test("interrupted exact request settles the retained scope", async () => {
  host.accept.mockRejectedValue(new Error("transport disconnected"));
  const { owner, run } = harness(); await run();
  const commandId = host.accept.mock.calls[0]![5] as string;
  const action: ActionExecution = { id: "action", sourceCommandId: commandId, projectId: "project", changeId: "change", domain: "acceptance", actor: { kind: "human" }, kind: "acceptChange", title: "Accept", presentation: "dialog", status: "failed", blocker: "actionExecution.interrupted", startedAtMs: 1, updatedAtMs: 2, deadlineAtMs: 3, resultSourceTurnId: null, steps: [], outputs: [], recoverable: true, revision: 1 };
  owner.applyAcceptObservation({ ...observation(commandId, false), closingState: "closed", actionExecution: action }, commandId);
  expectSettledAndReclaimed();
});
