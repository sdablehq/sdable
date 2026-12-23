import assert from "node:assert/strict";
import { required } from "../../../../quality/fixtures/assertions.ts";
import { afterEach, beforeEach, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { invoke, prepareAgentTarget, runAgentLogin, refreshAgentAccountAuthentication, warmAgentSession, preflightAccept, acceptChange, recoverAccept, getAcceptProgress, saveChangeReview } from "./desktop.ts";
import { errorReporter } from "./errorReporting.ts";
import { AppResponseError, commandOutcomeIsUnknown, errorPresentation, isAppResponse } from "./errors.ts";
import { ERROR_CATALOG, ERROR_CODES } from "./errorCatalog.ts";

let locale = "zh-CN";
beforeEach(() => {
  locale = "zh-CN";
  vi.stubGlobal("window", { localStorage: { getItem: () => locale } });
});
afterEach(() => {
  clearMocks();
  vi.unstubAllGlobals();
});

test("production invoke preserves raw results and unwraps successful envelopes", async () => {
  const data = { saved: true };
  mockIPC((command, args) => {
    assert.deepEqual(args, {});
    return command === "raw" ? data : { code: 0, data, message: "" };
  });
  assert.equal(await invoke("raw"), data);
  assert.equal(await invoke("envelope"), data);
  mockIPC(() => ({ code: 0, data: null, message: "" }));
  assert.equal(await invoke("void"), null);
});

test("review draft versions cross IPC as exact safe integers", async () => {
  const draftVersion = 9_007_199_254_740_991;
  let received: unknown;
  mockIPC((command, args) => {
    assert.equal(command, "save_change_review");
    received = (args as { expectedDraftVersion?: unknown }).expectedDraftVersion;
    return { candidateBasis: "basis", revision: 1, draftVersion, comments: { overall: "", requirements: {} } };
  });
  const saved = await saveChangeReview(
    "P",
    "C",
    { candidateBasis: "basis", revision: 1, draftVersion, comments: { overall: "", requirements: {} } },
    "command",
  );
  assert.equal(received, draftVersion);
  assert.equal(saved.draftVersion, draftVersion);
});

test("production invoke keeps identity, native payload and causes on response and rejection", async () => {
  const data = { errorId: "native-occurrence", module: "preview", sources: [{ message: "leaf detail" }] };
  const failure = { code: ERROR_CODES.previewIntegrationProtocol, data, message: "Native detail" };
  for (const reject of [false, true]) {
    mockIPC(() => { if (reject) throw failure; return failure; });
    await assert.rejects(invoke("inspect"), error => {
      assert.ok(error instanceof AppResponseError);
      assert.equal(error.code, failure.code);
      assert.equal(error.data, data);
      const projection = errorPresentation(error, "fallback");
      assert.equal(projection.errorId, data.errorId);
      assert.equal(required(projection.causes[0]).message, "leaf detail");
      assert.equal(projection.summary, required(ERROR_CATALOG[failure.code]).message["zh-CN"]);
      return true;
    });
  }
});

test("optional diagnostic metadata is unnecessary for a valid response or failure", async () => {
  for (const data of [null, { sources: [{ message: "legacy detail" }] }]) {
    const failure = { code: 40001, data, message: "stale" };
    assert.equal(isAppResponse(failure), true);
    mockIPC(() => { throw failure; });
    await assert.rejects(invoke("legacy"), error => {
      assert.ok(error instanceof AppResponseError);
      assert.equal(error.code, 40001);
      assert.equal(error.data, data);
      assert.equal(errorPresentation(error, "fallback").errorId, null);
      return true;
    });
  }
  for (const invalid of [{ code: 40001 }, { data: null, message: "missing code" }, { code: "40001", data: null, message: "invalid code" }]) {
    assert.equal(isAppResponse(invalid), false);
  }
});

test("native Error wrapping and unknown rejection keep causes and allow the next call", async () => {
  const original = new AppResponseError({ code: 40001, data: { errorId: "original" }, message: "stale" });
  mockIPC(() => { throw new Error("outer", { cause: original }); });
  await assert.rejects(invoke("wrapped"), error => {
    assert.ok(error instanceof AppResponseError);
    assert.equal(error.code, 40001);
    assert.equal(error.data, original.data);
    assert.equal(errorPresentation(error, "fallback").errorId, "original");
    return true;
  });
  for (locale of ["zh-CN", "en-US"]) {
    mockIPC(() => { throw new Error("transport disconnected"); });
    await assert.rejects(invoke("unknown"), error => {
      assert.ok(error instanceof AppResponseError);
      assert.equal(error.code, 90001);
      const projection = errorPresentation(error, "fallback", locale as "zh-CN" | "en-US");
      assert.equal(error.message, required(ERROR_CATALOG[90001]).message[locale as "zh-CN" | "en-US"]);
      assert.match(JSON.stringify(projection), /transport disconnected/);
      return true;
    });
  }
  mockIPC(() => ({ code: 0, data: "recovered", message: "" }));
  assert.equal(await invoke("recovered"), "recovered");
});


test("qualification owner can retire a failed read before reporting it", async () => {
  const failure = { code: 30501, message: "qualification failed", data: { errorId: "qualification-owner-report" } };
  const reported: unknown[] = [];
  const dispose = errorReporter.subscribe(report => {
    if (report.error instanceof AppResponseError && report.error.data === failure.data) reported.push(report.error);
  });
  try {
    mockIPC(() => failure);
    await assert.rejects(preflightAccept("project", "change", false), AppResponseError);
    assert.equal(reported.length, 0, "the observation owner decides whether the request is still applicable");
    await assert.rejects(preflightAccept("project", "change"), AppResponseError);
    assert.equal(reported.length, 1, "ordinary command failures remain reported");
  } finally { dispose(); }
});


test("Accept result owner receives transport provenance without premature failure reports", async () => {
  const reports: unknown[] = [];
  const dispose = errorReporter.subscribe(report => reports.push(report.error));
  const baseline = reports.length;
  try {
    for (const operation of [
      () => acceptChange("project", "change", 4, "basis", null, "request"),
      () => recoverAccept("project", "change", 4, "basis", "request"),
      () => getAcceptProgress("project", "change", "request"),
    ]) {
      mockIPC(() => { throw new Error("connection dropped"); });
      await assert.rejects(operation(), reason => commandOutcomeIsUnknown(reason));
      mockIPC(() => ({ code: 40001, data: { errorId: "host-refusal" }, message: "revision refused" }));
      await assert.rejects(operation(), reason => !commandOutcomeIsUnknown(reason));
      mockIPC(() => { throw { code: 40001, message: "legacy native refusal" }; });
      await assert.rejects(operation(), reason => !commandOutcomeIsUnknown(reason));
    }
    assert.equal(reports.length, baseline);
  } finally { dispose(); }
});

test("material changes remain local on both native response paths", async () => {
  const change = { kind: "gitMaterialChanged", detail: "worktree moved" };
  const reports: unknown[] = [];
  const unsubscribe = errorReporter.subscribe(report => reports.push(report));
  try {
    const before = reports.length;
    for (const rejected of [false, true]) {
      mockIPC(() => { if (rejected) throw change; return change; });
      await assert.rejects(invoke("inspect"), value => {
        assert.deepEqual(value, change);
        assert.equal(commandOutcomeIsUnknown(value), false);
        return true;
      });
    }
    assert.equal(reports.length, before);
  } finally { unsubscribe(); }
});

for (const [command, call] of [
  ["prepare_agent_target", () => prepareAgentTarget("cursor")],
  ["run_agent_login", () => runAgentLogin("cursor")],
  ["refresh_agent_account_authentication", () => refreshAgentAccountAuthentication("cursor")],
  ["warm_agent_session", () => warmAgentSession("session", "zh-CN")],
] as const) {
  test(command + " 两种响应原样交回阶段错误，仅独立故障和处理失败全局报告", async () => {
    const reported: unknown[] = [];
    const expected: unknown[] = [];
    const stop = errorReporter.subscribe(({ error }) => {
      if (error instanceof AppResponseError && error.diagnostic.errorId?.startsWith(command + "/")) reported.push(error.data);
    });
    try {
      for (const reject of [false, true]) {
        const context = { agentConnectionStage: "authentication" };
        for (const [kind, extra] of [
          ["local", { context }], ["storage", {}], ["unknown", { context: { agentConnectionStage: "other" } }],
          ["handling", { context, handlingErrors: [{ message: "storage failed" }] }],
        ] as const) {
          const errorId = [command, reject, kind].join("/");
          const failure = { code: 40501, message: "initialize", data: { errorId, ...extra } };
          mockIPC(name => { assert.equal(name, command); if (reject) throw failure; return failure; });
          await assert.rejects(call(), error => error instanceof AppResponseError && error.data === failure.data && error.diagnostic.errorId === errorId);
          if (kind !== "local") expected.push(failure.data);
        }
      }
      assert.deepEqual(reported, expected);
    } finally { stop(); }
  });
}
