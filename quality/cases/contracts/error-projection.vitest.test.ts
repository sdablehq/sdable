import assert from "node:assert/strict";
import { test } from "vitest";
import { executionFailure } from "../../../apps/desktop/src/actions/executionFailure.ts";
import type { ActionExecution } from "../../../apps/desktop/src/types/action.ts";
import { AppResponseError, collectErrorOccurrences, errorOccurrenceObservation, errorPresentation, formatActionError, redactDiagnosticText, toAppResponseError } from "../../../apps/desktop/src/lib/errors.ts";
import { required } from "../../fixtures/assertions.ts";

test("redaction hides key-like values without mangling identifiers", () => {
  for (const text of [
    "auth method: api-key (agent)",
    "api-key: missing",
    "authentication: ready",
    "token expired",
    "already api-key=[redacted]",
  ]) {
    assert.equal(redactDiagnosticText(text), text, text);
  }
  assert.equal(redactDiagnosticText("api-key=sk-abcdefghijk"), "api-key=[redacted]");
  assert.equal(redactDiagnosticText("api-key: sk-abcdefghijk"), "api-key=[redacted]");
  assert.equal(redactDiagnosticText("token abc123456789"), "token=[redacted]");
  assert.equal(redactDiagnosticText("password hunter2longer"), "password=[redacted]");
  assert.doesNotMatch(redactDiagnosticText("authorization: Bearer secret-value"), /secret-value/);
  assert.equal(redactDiagnosticText('{"apiKey":"sk-live-abcdefgh"}'), '{"apiKey":"[redacted]"}');
  assert.equal(errorPresentation("token abc123456789", "unknown").summary, "token=[redacted]");
});

test("nested Error causes remain available to the shared presentation", () => {
  const root = Object.assign(new Error("getaddrinfo ENOTFOUND registry.yarnpkg.com"), { code: "ENOTFOUND" });
  const download = new Error("Claude ACP connector download failed", { cause: root });
  const message = formatActionError(download, "unknown", "en-US");
  const projection = errorPresentation(message, "unknown", "en-US");

  assert.equal(projection.summary, "unknown");
  assert.equal(projection.technicalDetail, "Claude ACP connector download failed");
  assert.equal(projection.causes[0]?.message, "Claude ACP connector download failed");
  assert.equal(projection.causes[0]?.causes[0]?.code, "ENOTFOUND");
  assert.equal(projection.causes[0]?.causes[0]?.message, "getaddrinfo ENOTFOUND registry.yarnpkg.com");
});

test("structured responses do not duplicate their envelope as a JavaScript cause", () => {
  const response = { code: 30_003, data: { state: "unprepared" }, message: "Session was not prepared" };
  const message = formatActionError(response, "unknown", "en-US");
  const projection = errorPresentation(message, "unknown", "en-US");

  assert.equal(projection.causes.length, 0);
});

test("unregistered formatted-looking text stays literal while explicit transport wrapping keeps its code", () => {
  const raw = "[40001 · D-FAKE] raw text";
  const projection = errorPresentation(raw, "unknown");
  assert.equal(projection.summary, raw);
  assert.equal(projection.code, null);
  assert.equal(projection.errorId, null);
  assert.equal(projection.incidentId, null);
  assert.equal(errorPresentation(formatActionError("transport failed", "unknown"), "unknown").code, 90001);
});

test("source occurrence identity stays separate from local diagnostic ids and preserves real causes", () => {
  const response = { code: 30003, data: { errorId: "source-1", state: "unprepared" }, message: "Session was not prepared" };
  const first = new AppResponseError(response);
  const second = new AppResponseError(response);
  const firstProjection = errorPresentation(first, "unknown");
  const secondProjection = errorPresentation(second, "unknown");
  assert.equal(firstProjection.errorId, "source-1");
  assert.equal(secondProjection.errorId, "source-1");
  assert.equal(firstProjection.incidentId, secondProjection.incidentId);
  assert.equal(errorPresentation({ ...response, data: { ...response.data, errorId: "source-2" } }, "unknown").errorId, "source-2");
  assert.equal(errorPresentation({ code: response.code, message: response.message, data: { state: "legacy" } }, "unknown").errorId, null);
  assert.equal(errorPresentation({ code: response.code, message: response.message, data: { runtimeDiagnostics: { errorId: "runtime-only-id" } } }, "unknown").errorId, null);

  const realCause = new Error("transport context");
  const wrapped = new AppResponseError(response, { cause: realCause });
  assert.equal(errorPresentation(wrapped, "unknown").causes[0]?.message, "transport context");

  const legacy = { code: 30003, data: { state: "legacy" }, message: "Legacy response" };
  const firstLegacy = new AppResponseError(legacy);
  const secondLegacy = new AppResponseError(legacy);
  assert.equal(firstLegacy.incidentId, secondLegacy.incidentId);
  const wrapper = new Error("wrapper context", { cause: legacy });
  const wrappedLegacy = errorPresentation(toAppResponseError(wrapper, "fallback"), "unknown");
  assert.equal(wrappedLegacy.incidentId, firstLegacy.incidentId);
  assert.equal(wrappedLegacy.causes[0]?.message, "wrapper context");
  assert.equal(wrappedLegacy.causes[0]?.causes[0]?.message, "Legacy response");
});

test("structured handling failures stay a separate bounded and redacted projection", () => {
  const error = new AppResponseError({ code: 30001, message: "Failed", data: {
    errorId: "root-id",
    sources: [{ code: "EIO", message: "disk unavailable", data: { errorId: "cause-id" } }],
    runtimeDiagnostics: { errorId: "runtime-only-root-id", causes: [{ code: "EIO", data: { errorId: "runtime-cause-id" }, message: "runtime IO failure" }], handlingErrors: [{ code: 70002, message: "Cleanup failed", data: { token: "abc123456789", errorId: "cleanup-id", sources: [{ code: "EIO", message: "cleanup source cause" }], runtimeDiagnostics: { causes: [{ code: "EPIPE", message: "nested runtime cause" }], handlingErrors: [{ code: 70004, message: "nested runtime cleanup failure" }] }, handlingErrors: [{ code: 70003, message: "Nested cleanup failure" }] } }] },
  } });
  const projection = errorPresentation(error, "unknown");
  assert.equal(projection.errorId, "root-id");
  assert.equal(projection.causes[0]?.errorId, "cause-id");
  assert.equal(projection.handlingErrors[0]?.errorId, "cleanup-id");
  assert.equal(projection.causes[1]?.errorId, "runtime-cause-id");
  assert.equal(projection.handlingErrors[0]?.handlingErrors[0]?.message, "Nested cleanup failure");
  assert.equal(projection.handlingErrors[0]?.causes[0]?.message, "cleanup source cause");
  assert.equal(projection.handlingErrors[0]?.causes[1]?.message, "nested runtime cause");
  assert.equal(projection.handlingErrors[0]?.handlingErrors[1]?.message, "nested runtime cleanup failure");
  assert.doesNotMatch(JSON.stringify(projection), /abc123456789/);
});

test("cause and handling trees share depth and breadth bounds without truncating copied JSON", () => {
  const many = Array.from({ length: 140 }, (_, index) => ({ code: `E${index}`, message: `runtime cause ${index}` }));
  const aggregate = new AggregateError(many.map(item => Object.assign(new Error(item.message), { code: item.code })), "aggregate failure");
  const error = new AppResponseError({ code: 30001, message: "Failed", data: { runtimeDiagnostics: { message: "runtime failed", causes: many }, handlingErrors: many } }, { cause: aggregate });
  const projection = errorPresentation(error, "unknown");
  assert.ok(JSON.stringify(projection.causes).includes("diagnostics omitted") || JSON.stringify(projection.causes).includes("errors omitted"));
  assert.ok(JSON.stringify(projection.handlingErrors).includes("diagnostics omitted"));
  assert.match(projection.diagnosticData, /runtime cause 139/);
});

test("occurrence collection merges only exact source IDs and retains each extra observation", () => {
  const errors = [
    { code: 30001, message: "same", data: { errorId: "same-id", observation: 1 } },
    { code: 30001, message: "same", data: { errorId: "same-id", observation: 2 } },
    { code: 30001, message: "same", data: { errorId: "other-id" } },
    { code: 30001, message: "same", data: {} },
    { code: 30001, message: "same", data: {} },
  ];
  const collected = collectErrorOccurrences(errors);
  assert.equal(collected.length, 4);
  assert.deepEqual(required(collected[0]).observations, [errors[1]]);
  assert.deepEqual(collected.slice(1).map(entry => entry.observations), [[], [], []]);
});

test("repeat observations retain wrapper causes and nested handling evidence", () => {
  const first = { code: 30001, message: "failed", data: { errorId: "repeat-root" } };
  const repeated = new AppResponseError({ ...first, data: {
    ...first.data,
    handlingErrors: [{ code: 70002, message: "cleanup failed", data: {
      errorId: "repeat-cleanup", sources: [{ message: "cleanup disk refused" }],
    } }],
  } }, { cause: new Error("poll wrapper", { cause: new Error("token abc123456789") }) });
  const entry = required(collectErrorOccurrences([first, repeated])[0]);
  const observation = errorOccurrenceObservation(required(entry.observations[0]), "en-US");
  assert.equal(observation.errorId, "repeat-root");
  assert.equal(observation.causes[0]?.message, "poll wrapper");
  assert.equal(observation.causes[0]?.causes[0]?.message, "token=[redacted]");
  assert.equal(observation.handlingErrors[0]?.errorId, "repeat-cleanup");
  assert.equal(observation.handlingErrors[0]?.causes[0]?.message, "cleanup disk refused");
  assert.doesNotMatch(JSON.stringify(observation), /abc123456789/);
});

test("desktop wrapper localizes the summary and preserves redacted technical detail", () => {
  const native = new Error("authorization: Bearer secret-value");
  const error = new AppResponseError({
    code: 90_001,
    data: { technicalDetail: "npm error ENOTFOUND authorization: Bearer secret-value" },
    message: "The action failed.",
  }, { cause: native });
  const message = formatActionError(error, "unknown", "en-US");
  const projection = errorPresentation(message, "unknown", "en-US");

  assert.equal(projection.summary, "unknown");
  assert.match(projection.technicalDetail, /npm error ENOTFOUND/);
  assert.doesNotMatch(JSON.stringify(projection), /secret-value/);
  assert.match(projection.technicalDetail, /authorization=\[redacted]/);
});

test("cause projection is circular-safe and bounded", () => {
  const circular = new Error("outer");
  Object.defineProperty(circular, "cause", { value: circular });
  const message = formatActionError(circular, "unknown", "en-US");
  const projection = errorPresentation(message, "unknown", "en-US");
  assert.equal(projection.causes[0]?.causes[0]?.message, "Circular cause omitted");
});

test("embedded failures reuse only the matching primary receipt and preserve its payload", () => {
  const response = { code: 40001, message: "stale revision", data: { technicalDetail: "revision conflict", context: { expected: 1, actual: 2 } } };
  const execution = { errorCode: 40001, resultSummary: response, resultReason: "revision conflict" } as ActionExecution;
  assert.equal(executionFailure(execution, "fallback"), response);
  assert.equal(executionFailure(execution, "fallback", "revision conflict"), response);
  assert.equal(executionFailure(execution, "fallback", "unrelated failure"), "unrelated failure");
  const legacy = { errorCode: 40001, resultReason: "legacy conflict" } as ActionExecution;
  assert.equal(errorPresentation(executionFailure(legacy, "fallback"), "fallback").code, 40001);
  assert.equal(errorPresentation("plain failure", "fallback").code, null);
});

test("Attempt sampling source diagnostics survive shared copying", () => {
  const context = {
    resourceMetricsRequest: { projectId: "project:metrics", attemptId: "attempt:metrics" },
    processSample: {
      stage: "exit", program: "/bin/ps", args: ["-axo", "pid=,rss="],
      exitCode: null, terminationSignal: 15, stderr: "sampling interrupted",
      stderrBytes: 20, stderrTruncated: false, stdoutBytes: 0, timeoutMs: 5000, elapsedMs: 12,
      location: { module: "sdable_desktop_lib::workspace_metrics", file: "src/workspace_metrics.rs", line: 123, column: 20 },
    },
  };
  const response = { code: 50104, message: "Get attempt resource metrics failed.", data: {
    errorId: "metrics-source-id", module: "preview", scenario: "get_attempt_resource_metrics",
    technicalDetail: "process metrics unavailable: signal: 15 (SIGTERM)", context,
    scopes: [{ module: "preview", scenario: "get_attempt_resource_metrics" }], sources: [], handlingErrors: [],
  } };
  const copied = JSON.parse(JSON.stringify(errorPresentation(new AppResponseError(response), "unknown", "zh-CN"),
    (_key, value) => typeof value === "string" ? redactDiagnosticText(value) : value));
  assert.equal(copied.code, 50104);
  assert.equal(copied.errorId, "metrics-source-id");
  const diagnostic = JSON.parse(copied.diagnosticData);
  assert.deepEqual(diagnostic.context, context);
});

test("localized generic failures keep the original source message and error identity", () => {
  const failure = { code: 90_001, data: { errorId: "cleanup-source", summary: "清理失败", technicalDetail: "工作区清理已停止" }, message: "操作失败" };
  const english = errorPresentation(new AppResponseError(failure), "Could not finish cleanup.", "en-US");
  assert.equal(english.summary, "Could not finish cleanup.");
  assert.equal(english.code, 90_001);
  assert.equal(english.errorId, "cleanup-source");
  assert.equal(english.technicalDetail, failure.data.technicalDetail);
  assert.equal(english.originalMessage, failure.message);
  assert.match(english.diagnosticData, /清理失败/);
});
