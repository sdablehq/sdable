import assert from "node:assert/strict";
import { test } from "vitest";
import { ApplicationErrorResults } from "./applicationErrorResults.ts";
import { ErrorReporter, type ErrorReport } from "./errorReporting.ts";
import { AppResponseError } from "./errors.ts";
import { mcpToolResult } from "../../sidecars/mcp/mcp-tool-result.ts";
import { required } from "../../../../quality/fixtures/assertions.ts";

const failure = (id: string) => ({ code: 40501, message: "failed", data: { errorId: id, technicalDetail: "original detail" } });
const execution = (id: string, status: "active" | "failed" | "completed" = "failed") => ({
  id, projectId: "project", status, revision: 1, steps: [{ key: "implement", status: status === "failed" ? "failed" : "completed", detail: "original detail" }],
  resultSummary: status === "failed" ? failure(`execution:${id}`) : undefined, resultReason: status === "failed" ? "original detail" : null,
});
function setup() {
  const reporter = new ErrorReporter();
  const reports: ErrorReport[] = [];
  reporter.subscribe(report => reports.push(report));
  const report = (error: unknown, options?: Parameters<ErrorReporter["report"]>[1]) => reporter.report(error, options);
  return { reporter, reports, results: new ApplicationErrorResults(report) };
}

test("current blocked preparation snapshots report once and preserve diagnostics after dismissal", () => {
  const { results, reporter, reports } = setup();
  const snapshot = { requestId: "preparation", projectId: "project", revision: 2, status: "blocked", error: failure("preparation-error") };
  results.observeCommand("get_project_preparation", {}, snapshot, "read:1");
  reporter.dismiss(required(reports[0]).id);
  results.observeCommand("retry_project_preparation", {}, snapshot, "read:2");
  assert.equal(reports.length, 2);
  assert.equal(reports.at(-1)?.dismissed, true);
  assert.equal((required(reports[0]).error as AppResponseError).data, snapshot.error.data);
  results.observeCommand("get_project_preparation", {}, { ...snapshot, requestId: "retry", revision: 3, error: failure("new-error") }, "read:3");
  assert.equal(reports.length, 3);
  results.observeCommand("get_project_preparation", {}, { ...snapshot, error: failure("late-old-error") }, "old-read");
  assert.equal(reports.length, 3, "an older request cannot replace the current preparation observation");
});

test("exit, update and cleanup result adapters preserve the source rather than their legacy summaries", () => {
  const { results, reports } = setup();
  results.observeCommand("resolve_app_exit", {}, { failures: ["summary"], diagnostics: [failure("exit")] }, "exit");
  results.observeCommand("get_app_exit_request", {}, { phase: "failed", failures: ["summary"], diagnostics: [failure("exit")] }, "exit-read");
  results.observeCommand("install_app_update", {}, { phase: "failed", error: failure("update") }, "update");
  results.observeCommand("stop_project_execution", {}, { failures: [{ target: "agentTurns", resourceId: "turn", error: "summary", diagnostic: failure("cleanup") }] }, "cleanup");
  assert.equal(reports.length, 3);
  assert.deepEqual(reports.map(report => (report.error as AppResponseError).data), ["exit", "update", "cleanup"].map(id => failure(id).data));
});

test.each(["start_and_send_agent_message", "send_agent_message", "edit_interrupted_agent_message"])("%s leaves an Action-owned Turn to its source instead of reporting the string copy", command => {
  const { results, reports } = setup();
  results.observeCommand(command, {}, { session: { projectId: "project" }, turn: { id: "turn", status: "failed", actionExecutionId: "action", error: "legacy summary" } }, "send");
  assert.equal(reports.length, 0, "the source owns the original Action diagnostic instead of its string copy first");
  results.observeCommand(command, {}, { session: {}, turn: { id: "cancel", status: "interrupted", error: "interrupted" } }, "cancel");
  results.observeCommand("get_execution_readiness", {}, { eligible: false, error: "not a failure contract" }, "capability");
  results.observeCommand("get_change_history_detail", {}, { error: failure("history") }, "history");
  assert.equal(reports.length, 0);
  const failed = { session: {}, turn: { id: "failed", sessionId: "session", actionExecutionId: null, status: "failed", error: "turn failed" } };
  results.observeCommand(command, {}, failed, "first");
  results.observeCommand(command, {}, failed, "reread");
  assert.equal(reports.length, 1, "a failed Turn without an Action retains its own observation identity");
});

test("Accept and recovery report one failure for the same retained command", () => {
  const { results, reports } = setup();
  const progress = { projectId: "project", changeId: "change", commandId: "accept", failed: true, failure: "failed" };
  results.observeCommand("accept_change", {}, progress, "first");
  results.observeCommand("recover_accept", {}, progress, "second");
  assert.equal(reports.length, 1, "the same retained command failure is one observation");
});

test("tool outcomes stay in transcripts while source diagnostics notify once", () => {
  const { results, reports } = setup();
  const outcomes = [
    { isError: true, message: "Candidate needs a Scenario", data: { issues: ["missing Scenario"] } },
    { isError: true, message: "Storage failed", data: failure("tool") },
    { isError: false, message: "Receipt read", data: { status: "failed", error: failure("history") } },
  ];
  const messages = outcomes.map((outcome, index) => ({ eventId: `assistant:${index}`, parts: [{
    id: `tool:${index}`, kind: "toolCall", status: "complete", result: JSON.stringify(mcpToolResult(outcome)),
  }] }));
  results.observeCommand("send_agent_message", {}, {
    session: { id: "session" }, turn: { id: "current", status: "completed" }, transcript: { messages },
  }, "send");
  results.observeCommand("list_agent_events", {}, { messages }, "history");
  assert.equal(reports.length, 0, "neither a refusal nor tool text is a diagnostic producer");
  const diagnostic = { id: "tool", code: 40501, summary: "Storage failed", data: failure("tool").data };
  results.observeCommand("get_startup_diagnostics", {}, [diagnostic], "install-read");
  results.observeCommand("get_startup_diagnostics", {}, [diagnostic], "event-read");
  assert.equal(reports.length, 1);
  assert.deepEqual((required(reports[0]).error as AppResponseError).data, diagnostic.data);
});


test("update discovery errors retain their identity independently of retained installation errors", () => {
  const { results, reports, reporter } = setup();
  const installation = failure("installation");
  const check = { phase: "failed", error: { ...failure("update-discovery"), code: 90116 } };
  results.observeCommand("check_app_update", {}, { phase: "installationUncertain", error: installation, check }, "check");
  results.observeCommand("get_app_update", {}, { phase: "installationUncertain", error: installation, check }, "poll");
  assert.equal(reports.length, 2);
  assert.deepEqual(reports.map(report => (report.error as AppResponseError).data), [installation.data, check.error.data]);
  assert.deepEqual(reports.map(report => report.severity), ["error", "warning"]);
  reporter.dismiss(required(reports[1]).id);
  results.observeUpdate({ phase: "installationUncertain", error: installation, check: { phase: "checking", error: null } });
  assert.equal(results.updatePending(), true, "background polling continues while discovery is pending");
  results.observeUpdate({ phase: "installationUncertain", error: installation, check: { phase: "available", error: null } });
  assert.equal(results.updatePending(), false);
  assert.equal(reports.length, 3, "successful discovery does not reannounce or erase retained installation failures");
});

test("unavailable log reads stay silent and structured batch failures preserve occurrence identity", () => {
  const { results, reports } = setup();
  results.observeCommand("read_attempt_service_logs", {}, null, "retiring");
  assert.equal(reports.length, 0);
  const error = { code: 50103, message: "read failed", data: {
    errorId: "read-occurrence", module: "preview", scenario: "read_attempt_service_logs",
    technicalDetail: "No such file or directory", context: { logSource: { source: "Tilt", cursor: { offset: 42 } } },
  } };
  const batches = [{ source: "Tilt", cursor: null, start: 42, content: "", discontinuity: false, hasMore: false, error }];
  results.observeCommand("read_attempt_service_logs", {}, batches, "read:1");
  results.observeCommand("read_attempt_service_logs", {}, batches, "read:2");
  assert.equal(reports.length, 1);
  assert.deepEqual((required(reports[0]).error as AppResponseError).data, error.data);
});

test("历史与Turn消费同一Host报告资格，占用后的真实处理失败仍通知", () => {
  const { results, reports } = setup();
  const blocked = { code: 30101, message: "Provider rejection", data: {
    errorId: "session-access-source", sessionAccessBlocked: { reason: "inUse" }, reportable: false,
  } };
  const observe = (error: typeof blocked) => {
    results.observeCommand("list_agent_events", { sessionId: "original" }, { historyError: error, historySnapshotGeneration: 3 }, "history");
    results.observeCommand("send_agent_message", {}, { session: {}, turn: { id: "turn", sessionId: "original", status: "failed", error } }, "send");
  };
  observe(blocked);
  assert.equal(reports.length, 0);
  observe({ ...blocked, data: { ...blocked.data, reportable: true } });
  assert.equal(reports.length, 1, "Host marks real handling failure reportable; consumers preserve one source identity");
  assert.equal((reports[0]?.error as AppResponseError).diagnostic.errorId, blocked.data.errorId);
});

test("失败执行回执只交付执行状态，回执消费路径不请求全局通知", () => {
  const { results, reports } = setup();
  const failed = execution("gate");
  results.observeCommand("list_action_executions", { projectId: "project" }, [failed], "history-read");
  results.observeCommand("get_preview_runtime_status", { projectId: "project", executionId: "gate" }, { execution: failed }, "exact-read");
  results.observeCommand("verify_candidate", { projectId: "project", changeId: "change" }, failed, "verify");
  results.observeCommand("preview_runtime_action", { projectId: "project" }, { executionId: "gate" }, "preview");
  assert.equal(reports.length, 0, "an execution receipt alone never initiates a global notification");
  assert.equal((failed.resultSummary as { data: { errorId: string } }).data.errorId, "execution:gate");
});

test("实时诊断与启动回读都隔离 Agent 连接故障并保留任务监督故障", () => {
  const { results, reports } = setup();
  const local = { id: "cursor", component: "hostTasks", scenario: "connection", code: 40501,
    summary: "failed", technicalDetail: "initialize", data: { context: { agentConnectionStage: "authentication" } } };
  const supervision = { ...local, id: "supervision", scenario: "hostTaskSupervisionFailed", data: failure("supervision").data };
  results.observeStartupDiagnostic(local);
  results.observeCommand("get_startup_diagnostics", {}, [local, supervision], "startup");
  assert.deepEqual(reports.map(report => (report.error as AppResponseError).data), [supervision.data]);
});
