import assert from "node:assert/strict";
import { test } from "vitest";
import { mcpToolResult } from "../../../apps/desktop/sidecars/mcp/mcp-tool-result.ts";
import { ERROR_CATALOG, ERROR_CODES } from "../../../apps/desktop/src/lib/errorCatalog.ts";
import { AppResponseError, errorPresentation, formatActionError, toAppResponseError } from "../../../apps/desktop/src/lib/errors.ts";
import { required } from "../../fixtures/assertions.ts";


test("scoped errors keep localized summaries, source chains and redacted diagnostic context", () => {
  const code = ERROR_CODES.previewIntegrationWorkspace;
  const native = { code, message: "Host fallback", data: {
    module: "preview", scenario: "integration.workspace", technicalDetail: "workspace denied",
    scopes: [{ module: "preview", scenario: "integration.workspace" }, { module: "change", scenario: "approve_and_run_change" }],
    sources: [{ message: "permission denied authorization: Bearer secret-value" }, {
      name: "IoError", message: "filesystem rejected read", code: "EACCES",
      stack: "IoError at /Users/fixture/private-file",
    }],
  } };
  for (const locale of ["zh-CN", "en-US"] as const) {
    const error = new AppResponseError(native);
    const projection = errorPresentation(formatActionError(error, "fallback", locale), "fallback", locale);
    assert.equal(projection.code, code);
    assert.equal(projection.summary, required(ERROR_CATALOG[code]).message[locale]);
    assert.equal(projection.module, "preview");
    assert.equal(projection.scenario, "integration.workspace");
    assert.equal(required(projection.scopes[1]).module, "change");
    const outerCause = required(projection.causes[0]);
    const sourceCause = required(outerCause.causes[0]);
    assert.equal(sourceCause.message, "filesystem rejected read");
    assert.equal(outerCause.name, "Error");
    assert.equal(sourceCause.name, "IoError");
    assert.equal(sourceCause.code, "EACCES");
    assert.equal(sourceCause.stack, "IoError at /Users/[user]/private-file");
    assert.doesNotMatch(JSON.stringify(projection), /secret-value/);
  }
});

test("unclassified transport errors remain distinct from known Host failures", () => {
  const projection = errorPresentation(formatActionError(new Error("connection lost"), "fallback"), "fallback");
  assert.equal(projection.code, 90_001);
  assert.equal(projection.technicalDetail, "connection lost");
  assert.equal(projection.scenario, null);
  assert.notEqual(ERROR_CODES.install_preview_bundle, ERROR_CODES.install_agent_connector);
  assert.notEqual(ERROR_CODES.previewIntegrationProtocol, ERROR_CODES.previewIntegrationStaleMaterial);
});

test("Agent MCP flags coded failures without changing their envelope or successful results", () => {
  const failed = { code: ERROR_CODES.previewIntegrationProtocol, data: { errorId: "agent-source-occurrence-0001", module: "preview", scenario: "integration.protocol" }, message: "Invalid planner result" };
  const outcome = { isError: true, message: failed.message, data: { ...failed.data, code: failed.code } };
  const result = mcpToolResult(outcome);
  assert.equal(result.isError, true);
  assert.deepEqual(result.structuredContent, { message: outcome.message, data: outcome.data });
  assert.equal(result.structuredContent?.data.errorId, failed.data.errorId);
  const content = required(result.content[0]);
  assert.equal(content.type, "text");
  if (content.type === "text") {
    const textEnvelope = JSON.parse(content.text);
    assert.deepEqual(textEnvelope, result.structuredContent);
    assert.equal(textEnvelope.data.errorId, failed.data.errorId);
  }
  const appError = toAppResponseError(failed, "unknown");
  assert.equal(errorPresentation(appError, "unknown").errorId, failed.data.errorId);
  assert.throws(() => mcpToolResult({ code: 0, data: { saved: true }, message: "" }), /Invalid Sdable tool outcome/);
  assert.equal(mcpToolResult({ isError: false, message: "Process result read", data: { code: 7, stdout: "process result" } }).isError, false);
});


test("40001 survives causal wrapping, repeated formatting and native-to-Agent transport", () => {
  const envelope = { code: 40001, message: "stale", data: { errorId: "stale-agent-occurrence-2026", context: { expected: 1, actual: 2 }, technicalDetail: "stale revision", module: "change" } };
  const original = new AppResponseError(envelope);
  assert.equal(toAppResponseError(original, "unknown"), original);
  const wrapped = toAppResponseError(new Error("handler failed", { cause: original }), "unknown");
  assert.ok(wrapped instanceof AppResponseError);
  assert.equal(wrapped.code, 40001);
  assert.equal(wrapped.data, envelope.data);
  const rendered = formatActionError(wrapped, "unknown");
  assert.equal(formatActionError(rendered, "unknown"), rendered);
  const agent = mcpToolResult({ isError: true, message: envelope.message, data: { ...envelope.data, code: envelope.code } });
  assert.equal(agent.isError, true);
  assert.deepEqual(agent.structuredContent, { message: envelope.message, data: { ...envelope.data, code: envelope.code } });
  assert.equal(errorPresentation(envelope, "unknown").errorId, envelope.data.errorId);
  const content = required(agent.content[0]);
  if (content.type === "text") assert.equal(JSON.parse(content.text).data.errorId, envelope.data.errorId);
  assert.equal(errorPresentation(wrapped, "unknown").code, 40001);
});

test("arbitrary diagnostic JSON stays intact and retained errors do not rely on the incident cache", () => {
  for (const data of [null, 42, "payload", [1, { retained: true }], { context: { module: "user value", token: "secret-value" }, sources: [] }]) {
    const error = toAppResponseError({ code: 40001, data, message: "stale" }, "unknown");
    assert.ok(error instanceof AppResponseError);
    for (let i = 0; i < 110; i++) new AppResponseError({ code: 90001, data: {}, message: "noise" });
    assert.deepEqual(error.data, data);
    const projection = errorPresentation(error, "unknown");
    assert.equal(projection.code, 40001);
    assert.doesNotMatch(projection.diagnosticData, /secret-value/);
    if (data === null) assert.equal(projection.diagnosticData, "");
    else if (typeof data !== "object" || Array.isArray(data)) assert.deepEqual(JSON.parse(projection.diagnosticData), data);
  }
});

test("numeric coded Error retains its payload instead of becoming unknown", () => {
  const data = { expected: 1, actual: 2 };
  const caught = Object.assign(new Error("stale"), { code: 40001, data });
  const error = toAppResponseError(caught, "unknown");
  assert.ok(error instanceof AppResponseError);
  assert.equal(error.code, 40001);
  assert.equal(error.data, data);
});


test("raw text that resembles a formatted code is not treated as a typed failure", () => {
  const rendered = formatActionError("[40001 · D-FAKE] unclassified text", "unknown");
  assert.match(rendered, /^\[90001 · D-/);
});
