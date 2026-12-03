import { ordinaryProjectionReadsPaused, setProjectionExitPaused, setProjectionUpdatePhase } from "../actions/readAdmission.ts";
import { classifyLifecycleSubmission, shouldRestoreComposerDraft } from "../features/chat/composerSubmission.ts";
import assert from "node:assert/strict";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { test, vi } from "vitest";
import { invoke } from "./desktop.ts";
import { toAppResponseError, errorPresentation, formatActionError } from "./errors.ts";
import { ErrorReporter, errorReporter, reportedOperation } from "./errorReporting.ts";
import { installApplicationErrorReporting } from "./applicationErrorReporting.ts";
import { mcpToolResult } from "../../sidecars/mcp/mcp-tool-result.ts";
import { ApplicationErrorResults } from "./applicationErrorResults.ts";

const refusal = { kind: "notAdmitted", reason: "applicationClosing" } as const;
test("native refusal survives public invoke, conversion, operation and unhandled rejection without failure identity", async () => {
  const localStorage = { getItem: () => "en-US" };
  const browser = Object.assign(new EventTarget(), { localStorage });
  vi.stubGlobal("document", new EventTarget());
  vi.stubGlobal("window", { localStorage });
  mockIPC(() => { throw refusal; });
  const reports: unknown[] = [];
  const stopReports = errorReporter.subscribe(report => reports.push(report));
  try {
    await assert.rejects(invoke("save_change"), reason => reason === refusal);
    assert.strictEqual(toAppResponseError(refusal, "failed"), refusal);
    await assert.rejects(reportedOperation(async () => { throw refusal; }), reason => reason === refusal);
    clearMocks();
    vi.stubGlobal("window", browser);
    const stop = installApplicationErrorReporting();
    const rejected = new Event("unhandledrejection");
    Object.defineProperty(rejected, "reason", { value: refusal });
    browser.dispatchEvent(rejected);
    stop();
    assert.deepEqual(reports, []);
    const presentation = errorPresentation(refusal, "failed", "en-US");
    assert.equal(presentation.code, null);
    assert.equal(presentation.incidentId, null);
    assert.equal(presentation.errorId, null);
    assert.match(formatActionError(refusal, "failed", "en-US"), /not executed/);
  } finally {
    stopReports();
    vi.unstubAllGlobals();
  }
});

test("MCP communicates lifecycle refusal without manufacturing a fault", () => {
  const outcome = { isError: true, message: "Request was not executed because the application is closing", data: refusal };
  const wire = mcpToolResult(outcome);
  assert.equal(wire.isError, true);
  assert.deepEqual(wire.structuredContent, { message: outcome.message, data: refusal });
  const reports: unknown[] = [];
  const results = new ApplicationErrorResults(error => reports.push(error));
  results.observeCommand("send_agent_message", {}, {
    session: {}, turn: { status: "completed" }, transcript: { messages: [{ parts: [{ result: JSON.stringify(wire) }] }] },
  }, "send");
  assert.deepEqual(reports, []);
  const reporter = new ErrorReporter();
  for (const error of [new Error("application is closing"), { code: 90803, message: "closing", data: { errorId: "real" } },
    { ...refusal, code: 90803, message: "real failure", data: null }]) assert.ok(reporter.report(error));
});

test("explicit refused Agent submission restores the unchanged Composer draft without a durable read", () => {
  const result = classifyLifecycleSubmission(refusal, "en-US");
  const snapshot = { composerIdentity: "p:session", draft: "unsent text", draftRevision: 2, composerRevision: 4 };
  assert.equal(shouldRestoreComposerDraft(result!, snapshot, { ...snapshot, draft: "", hasAttachments: false }), true);
  assert.equal(shouldRestoreComposerDraft(result!, snapshot, { ...snapshot, composerIdentity: "other", draft: "", hasAttachments: false }), false);
  assert.equal(classifyLifecycleSubmission({ code: 90803, message: "closing", data: null }, "en-US"), null);
});

test("update live facts and newer requests prevent a delayed snapshot from reopening ordinary reads", () => {
  const errors: unknown[] = [];
  const results = new ApplicationErrorResults(error => errors.push(error));
  const basis = results.updateSnapshotBasis();
  const failure = { code: 40501, message: "real update failure", data: { errorId: "update-during-closing" } };
  try {
    results.observeUpdate({ phase: "stopping", error: null });
    assert.equal(ordinaryProjectionReadsPaused(), true);
    results.observeCommand("get_app_update", {}, { phase: "ready", error: failure }, "old", { basis, commandSequence: 1 });
    assert.equal(ordinaryProjectionReadsPaused(), true, "pre-event snapshot cannot resume reads");
    assert.deepEqual(errors, [failure], "real failures remain observable even in stale lifecycle snapshots");
    const currentBasis = results.updateSnapshotBasis();
    results.observeCommand("get_app_update", {}, { phase: "installing", error: null }, "new", { basis: currentBasis, commandSequence: 3 });
    results.observeCommand("get_app_update", {}, { phase: "ready", error: null }, "late", { basis: currentBasis, commandSequence: 2 });
    assert.equal(ordinaryProjectionReadsPaused(), true);
    setProjectionExitPaused(true);
    results.observeCommand("get_app_update", {}, { phase: "ready", error: null }, "restored", { basis: currentBasis, commandSequence: 4 });
    assert.equal(ordinaryProjectionReadsPaused(), true, "remaining exit fact still pauses reads");
    setProjectionExitPaused(false);
    assert.equal(ordinaryProjectionReadsPaused(), false);
  } finally {
    setProjectionExitPaused(false);
    setProjectionUpdatePhase("ready");
  }
});
