import assert from "node:assert/strict";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { test, vi, type TestContext } from "vitest";
import { copyText } from "./clipboard.ts";
import { errorReporter, type ErrorReport } from "./errorReporting.ts";
import { errorPresentation } from "./errors.ts";

function platform(t: TestContext, native: boolean, invoke: (command: string, args?: { text?: string }) => Promise<void>, writeText: (text: string) => Promise<void>) {
  vi.stubGlobal("isTauri", native);
  vi.stubGlobal("window", {});
  vi.stubGlobal("navigator", { clipboard: { writeText } });
  t.onTestFinished(() => {
    clearMocks();
    vi.unstubAllGlobals();
  });
  mockIPC((command, args) => invoke(command, args as { text?: string } | undefined));
}

test("native copying preserves full text and waits for the system write without accessing the WebView clipboard", async t => {
  let completeWrite!: () => void;
  const write = new Promise<void>(resolve => { completeWrite = resolve; });
  const calls: { command: string; text: string | undefined }[] = [];
  platform(t, true, (command, args) => {
    calls.push({ command, text: args?.text });
    return write;
  }, async () => { assert.fail("WebView clipboard must not be accessed in Tauri"); });
  const text = "完整诊断\n" + "detail ".repeat(20000) + "\nEND";
  let completed = false;
  const pending = copyText(text).then(() => { completed = true; });
  await vi.waitUntil(() => calls.length === 1);
  assert.deepEqual(calls, [{ command: "plugin:clipboard-manager|write_text", text }]);
  assert.equal(completed, false);
  completeWrite();
  await pending;
  assert.equal(completed, true);
});

test("native failure retains its original cause and reports once; only explicit retry writes again", async t => {
  const failure = new Error("Native clipboard unavailable");
  const calls: string[] = [];
  let denied = true;
  platform(t, true, async (_command, args) => {
    calls.push(args?.text ?? "");
    if (denied) throw failure;
  }, async () => { assert.fail("native failure must not fall back to a browser write"); });
  const reports: ErrorReport[] = [];
  const stop = errorReporter.subscribe(report => reports.push(report));
  t.onTestFinished(() => { stop(); for (const report of reports) errorReporter.dismiss(report.id); });
  await assert.rejects(copyText("same diagnostic", { locale: "zh-CN", title: "复制失败" }), error => error === failure);
  assert.deepEqual(calls, ["same diagnostic"]);
  assert.equal(reports.length, 1);
  assert.equal(reports[0]?.title, "复制失败");
  assert.equal(errorPresentation(reports[0]?.error, "failed", "zh-CN").causes[0]?.message, failure.message);
  denied = false;
  await copyText("same diagnostic");
  assert.deepEqual(calls, ["same diagnostic", "same diagnostic"]);
  assert.equal(reports.length, 1);
});

test("browser copying retains rejection and retry even when fixture IPC is available", async t => {
  const failure = new DOMException("Clipboard denied", "NotAllowedError");
  const calls: string[] = [];
  let denied = true;
  platform(t, false, async () => { assert.fail("browser fixture IPC does not own a native clipboard"); }, async text => {
    calls.push(text);
    if (denied) throw failure;
  });
  const reports: ErrorReport[] = [];
  const stop = errorReporter.subscribe(report => reports.push(report));
  t.onTestFinished(() => { stop(); for (const report of reports) errorReporter.dismiss(report.id); });
  await assert.rejects(copyText("browser diagnostic"), error => error === failure);
  assert.deepEqual(calls, ["browser diagnostic"]);
  assert.equal(reports.length, 1);
  denied = false;
  await copyText("browser diagnostic");
  assert.deepEqual(calls, ["browser diagnostic", "browser diagnostic"]);
});
