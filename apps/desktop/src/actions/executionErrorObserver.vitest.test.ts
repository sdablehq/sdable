import assert from "node:assert/strict";
import { test } from "vitest";
import type { ActionExecution } from "../types/action";
import { ErrorReporter, type ErrorReport } from "../lib/errorReporting.ts";
import { ExecutionErrorObserver } from "./executionErrorObserver.ts";
import { required } from "../../../../quality/fixtures/assertions.ts";

const execution = (id: string, status: ActionExecution["status"], revision = 1): ActionExecution => ({
  id, projectId: "project", domain: "change", kind: "approveAndRun", title: "Approve and Run", actor: { kind: "human" },
  presentation: "inline", status, revision, startedAtMs: 1, updatedAtMs: revision, deadlineAtMs: 100, resultSourceTurnId: null,
  steps: [], outputs: [], recoverable: true,
  resultSummary: status === "failed" ? { code: 40501, message: "approval failed", data: { errorId: `failure:${id}` } } : undefined,
});
function setup() {
  const reporter = new ErrorReporter();
  const reports: ErrorReport[] = [];
  reporter.subscribe(report => reports.push(report));
  return { reporter, reports, observer: new ExecutionErrorObserver((error, options) => reporter.report(error, options)) };
}

test("an accepted Change operation recovers its exact failure without a view or event", () => {
  const { observer, reports } = setup();
  observer.track({ projectId: "project", executionId: "accepted" });
  observer.reconcile("project", [execution("unrelated", "failed"), execution("accepted", "failed")], ["accepted"]);
  assert.equal(reports.length, 1);
  assert.equal(required(reports[0]).title, "Approve and Run");
  assert.equal(observer.pendingReferences().length, 0);
});

test("live failed receipts do not require a preceding active event and remain closed after repeated reads", () => {
  const { observer, reporter, reports } = setup();
  observer.observe(execution("live", "failed", 4), "live");
  observer.observe(execution("live", "active", 2), "live");
  assert.equal(observer.pendingReferences().length, 0, "late active events cannot regress a terminal observation");
  reporter.dismiss(required(reports[0]).id);
  observer.reconcile("project", [execution("live", "failed", 5)], []);
  assert.equal(reports.length, 2, "only the original report and explicit close were delivered");
  assert.equal(reports.at(-1)?.dismissed, true);
  observer.observe(execution("retry", "failed"), "live");
  assert.equal(reports.length, 3);
});

test("history remains silent, while an active receipt becomes current and a racing admission is recovered", () => {
  const { observer, reports } = setup();
  observer.observe(execution("history", "failed"));
  observer.observe(execution("history", "failed", 2), "live");
  assert.equal(reports.length, 0);
  observer.observe(execution("running", "active"));
  observer.reconcile("project", [execution("history", "failed", 2), execution("running", "failed", 2)], ["running"]);
  assert.equal(reports.length, 1);
  observer.observe(execution("fast", "failed"));
  observer.track({ projectId: "project", executionId: "fast" });
  assert.equal(reports.length, 2, "admission identity establishes a current operation even after an earlier list read");
});

test("completed, cancelled and absent receipts never imply failure or substitute another project", () => {
  const { observer, reports } = setup();
  observer.observe(execution("completed", "completed"), "live");
  observer.observe(execution("cancelled", "cancelled"), "live");
  observer.track({ projectId: "project", executionId: "missing" });
  observer.reconcile("project", [{ ...execution("missing", "failed"), projectId: "other" }], ["missing"]);
  assert.equal(reports.length, 0);
  assert.equal(observer.pendingReferences().length, 0);
});

test("a complete read cannot remove an operation admitted after that read began", () => {
  const { observer, reports } = setup();
  observer.track({ projectId: "project", executionId: "first" });
  const requested = observer.pendingReferences().map(ref => ref.executionId);
  observer.track({ projectId: "project", executionId: "second" });
  observer.reconcile("project", [execution("first", "completed")], requested);
  assert.deepEqual(observer.pendingReferences(), [{ projectId: "project", executionId: "second" }]);
  observer.reconcile("project", [execution("first", "completed"), execution("second", "failed")], ["second"]);
  assert.equal(reports.length, 1);
  assert.equal(observer.pendingReferences().length, 0);
});

test("observed progress keeps the exact recovery identity without requesting an immediate read", () => {
  const { observer } = setup();
  const readRequests: unknown[] = [];
  const stop = observer.subscribe(() => readRequests.push(observer.pendingReferences()));
  try {
    const observed = { projectId: "project", executionId: "observed" };
    observer.observe(execution(observed.executionId, "active"), "live");
    observer.track(observed);
    assert.deepEqual(observer.pendingReferences(), [observed]);
    assert.deepEqual(readRequests, []);
    const missing = { projectId: "project", executionId: "missing" };
    observer.track(missing);
    assert.equal(readRequests.length, 1);
    observer.observe(execution(observed.executionId, "completed", 2), "live");
    assert.deepEqual(observer.pendingReferences(), [missing]);
  } finally { stop(); }
});
