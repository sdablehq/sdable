import assert from "node:assert/strict";
import { afterEach, test, vi } from "vitest";

afterEach(() => { vi.restoreAllMocks(); vi.unstubAllGlobals(); });
import { AppResponseError } from "./errors.ts";
import { ErrorReporter, type ErrorReport } from "./errorReporting.ts";
import { required } from "../../../../quality/fixtures/assertions.ts";

const failure = (errorId: string, detail = "initial") => ({ code: 40501, message: "Preview failed", data: { errorId, technicalDetail: detail } });

test("a failure before the outlet mounts survives until explicit dismissal", () => {
  const reporter = new ErrorReporter();
  const id = reporter.report(failure("early"));
  const delivered: ErrorReport[] = [];
  const stop = reporter.subscribe(report => delivered.push(report));
  assert.equal(delivered.length, 1);
  assert.equal(required(delivered[0]).id, id);
  stop();
  reporter.dismiss(id);
  reporter.subscribe(report => delivered.push(report));
  assert.equal(delivered.length, 1, "remount does not resurrect a dismissed failure");
});

test("response, event and repeated reads preserve one source and all new evidence", () => {
  const reporter = new ErrorReporter();
  const delivered: ErrorReport[] = [];
  reporter.subscribe(report => delivered.push(report));
  const response = new AppResponseError(failure("same"));
  const first = reporter.report(response);
  assert.equal(reporter.report(failure("same")), first);
  assert.equal(delivered.length, 1, "equivalent reads do not grow diagnostic observations");
  assert.equal(reporter.report(failure("same", "cleanup also failed")), first);
  assert.equal(delivered.at(-1)?.additionalDiagnostics.length, 1);
  reporter.dismiss(first);
  reporter.report(failure("same", "final unresolved resource"));
  assert.equal(delivered.at(-1)?.dismissed, true);
  assert.equal(delivered.at(-1)?.additionalDiagnostics.length, 2);
  assert.notEqual(reporter.report(failure("retry")), first, "a later failure is independently reportable");
});

test("legacy observations need an exact relation; identical text never identifies a failure", () => {
  const reporter = new ErrorReporter();
  const delivered: ErrorReport[] = [];
  reporter.subscribe(report => delivered.push(report));
  const first = reporter.report("failed", { observationKey: "execution:one" });
  assert.equal(reporter.report("failed", { observationKey: "execution:one" }), first);
  assert.notEqual(reporter.report("failed", { observationKey: "execution:two" }), first);
  assert.notEqual(reporter.report("failed"), reporter.report("failed"));
  assert.equal(delivered.length, 4);
  assert.equal(required(delivered[0]).error, "failed", "no source identity or category is invented for text");
});

test("legacy structured rereads do not accumulate generated presentation IDs as new diagnostics", () => {
  const reporter = new ErrorReporter();
  const delivered: ErrorReport[] = [];
  reporter.subscribe(report => delivered.push(report));
  const legacy = { code: 40501, message: "failed", data: null };
  for (let index = 0; index < 10; index++) reporter.report({ ...legacy }, { observationKey: "execution:legacy" });
  assert.equal(delivered.length, 1);
  reporter.report({ ...legacy, message: "additional original detail" }, { observationKey: "execution:legacy" });
  assert.equal(delivered.at(-1)?.additionalDiagnostics.length, 1);
});

test("outer recovery and unhandled rejection of the same object do not double report", () => {
  const reporter = new ErrorReporter();
  const source = new AppResponseError({ code: 40001, message: "rejected", data: { reason: "fixture" } });
  const first = reporter.report(source, { observationKey: "request:one" });
  assert.equal(reporter.report(source), first);
  assert.equal(reporter.report(new Error("while saving", { cause: source })), first);
  assert.notEqual(reporter.report(source, { observationKey: "request:two" }), first, "different legacy requests are not inferred to be one failure");
});

test("a broken outlet cannot replace the error delivered to other consumers", () => {
  const reporter = new ErrorReporter();
  const source = failure("primary");
  const diagnostics: unknown[][] = [];
  vi.spyOn(console, "error").mockImplementation((...values) => { diagnostics.push(values); });
  try {
    reporter.report(source);
    assert.doesNotThrow(() => reporter.subscribe(() => { throw new Error("outlet broken"); }));
    const delivered: ErrorReport[] = [];
    reporter.subscribe(report => delivered.push(report));
    reporter.report(source);
    assert.equal((required(delivered[0]).error as AppResponseError).data, source.data);
    assert.equal(diagnostics.length, 1);
  } finally { vi.restoreAllMocks(); }
});

test("preference storage failure cannot mask the primary error during reporting or rendering", () => {
  vi.stubGlobal("navigator", { language: "zh-CN" });
  vi.stubGlobal("window", { get localStorage() { throw new Error("storage unavailable"); } });
  try {
    const reporter = new ErrorReporter();
    const reports: ErrorReport[] = [];
    reporter.subscribe(report => reports.push(report));
    const source = failure("original");
    assert.doesNotThrow(() => reporter.report(source));
    assert.equal((required(reports[0]).error as AppResponseError).data, source.data);
    assert.equal(required(reports[0]).locale, "zh-CN");
  } finally {
    vi.unstubAllGlobals();
  }
});

test("Host纯占用不通知，后续handling失败保留同一来源且仍报告", () => {
  const reporter = new ErrorReporter();
  const delivered: ErrorReport[] = [];
  reporter.subscribe(report => delivered.push(report));
  const blocked = { code: 30101, message: "session in use", data: {
    errorId: "occupied-source", sessionAccessBlocked: { reason: "inUse" }, reportable: false,
    context: { agentSessionAccess: { reason: "inUse" } }, handlingErrors: [] as unknown[],
  } };
  assert.equal(reporter.report(new AppResponseError(blocked)), null);
  assert.equal(reporter.report(blocked), null);
  assert.equal(delivered.length, 0);
  const withHandling = { ...blocked, data: { ...blocked.data, reportable: true,
    handlingErrors: [{ code: 90001, message: "cleanup failed", data: { errorId: "handling-source" } }],
  } };
  const id = reporter.report(withHandling);
  assert.ok(id);
  assert.equal(reporter.report(withHandling), id);
  assert.equal(delivered.length, 1);
  assert.equal((delivered[0]?.error as AppResponseError).diagnostic.errorId, "occupied-source");
  assert.ok(reporter.report({ ...blocked, data: { errorId: "unknown-source" } }), "text alone retains normal reporting");
  assert.ok(reporter.report({ ...blocked, data: { errorId: "historical-source", context: blocked.data.context } }), "historical context alone never suppresses reporting");
});

test("a warning escalates in place when handling fails and the diagnostic identity survives", () => {
  const reporter = new ErrorReporter();
  const reports: ErrorReport[] = [];
  reporter.subscribe(report => reports.push(report));
  const source = failure("optional-failure");
  const id = reporter.report(source, { severity: "warning", locale: "en-US" });
  assert.equal(reporter.report(source, { locale: "en-US" }), id);
  assert.equal(reports.length, 1);
  assert.equal(required(reports[0]).severity, "warning");
  const cleanup = { ...source, data: { ...source.data, handlingErrors: [{ code: 90001, message: "cleanup failed", data: { errorId: "cleanup-occurrence" } }] } };
  assert.equal(reporter.report(cleanup, { severity: "warning", locale: "en-US" }), id);
  assert.equal(reports.length, 2);
  assert.equal(reports[1]?.severity, "error");
  assert.equal(reports[1]?.title, "Error");
  assert.deepEqual((reports[1]?.error as AppResponseError).data, source.data);
});
