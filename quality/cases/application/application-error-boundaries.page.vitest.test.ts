import { mergeConfig } from "vite";
import { browserFixtureConfig, prepareBrowserFixture, type PreparedBrowserFixture } from "../../config/browser-fixture.ts";
import { beforeAll, afterAll } from "vitest";
import { test } from "../../fixtures/browser/ui-test.ts";
import { expect } from "@playwright/test";
let server: PreparedBrowserFixture;
let url: string;
beforeAll(async () => {
  server = await prepareBrowserFixture(mergeConfig(browserFixtureConfig(new URL("./fixtures/application-error-boundaries/entry.tsx", import.meta.url)), {
  }));
  url = server.resolvedUrls!.local[0]!;
});
afterAll(() => server?.close());
test("unmodified command callers report rejection and nonzero envelopes before the outlet mounts", async ({ page }) => {
  await page.goto(`${url}?late-outlet`);
  await page.evaluate(async () => {
    const w = window as any;
    await w.command("new-caller");
    w.results["envelope"] = w.failure("envelope");
    await w.command("envelope");
    w.mount();
  });
  await expect(page.locator(".error-notification")).toHaveCount(2);
  expect(await page.evaluate(() => (window as any).caught.data.errorId)).toBe("envelope");
  expect(await page.evaluate(() => (window as any).calls.filter((value: any) => value.command === "new-caller").length)).toBe(1);
});
test("current MCP refusals and legacy tool history remain silent without a Host diagnostic", async ({ page }) => {
  await page.goto(url);
  await expect.poll(()=>page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==='get_startup_diagnostics').length)).toBeGreaterThan(0);
  await page.evaluate(async () => {
    const w = window as any;
    const structuredContent={message:"Context reference is unavailable"};
    const part = { id: "tool", kind: "toolCall", status: "incomplete", resultTruncated: false,
      result: JSON.stringify({ isError: true, structuredContent, content: [{type:'text',text:JSON.stringify(structuredContent)}] }) };
    w.emit("sdable-agent-message-updated", { sessionId: "offscreen-session", eventId: "assistant:current", parts: [{ index: 0, part, appendText: false }] });
    w.results.send_agent_message = { session: { id: "offscreen-session" }, turn: { id: "current", status: "completed" },
      transcript: { messages: [{ eventId: "assistant:current", parts: [part] },
        { eventId: "assistant:history", parts: [{ ...part, result: JSON.stringify(w.failure("old-tool")) }] }] } };
    await w.command("send_agent_message");
    window.dispatchEvent(new Event('focus'));
  });
  await expect(page.locator(".error-notification")).toHaveCount(0);
  await expect(page.getByLabel("Draft", { exact: true })).toHaveValue("Keep the draft");
});
test("a startup diagnostic committed during the first read appears once", async ({ page }) => {
  await page.goto(`${url}?hold-startup-diagnostic-read`);
  await page.waitForFunction(() => Boolean((window as any).releaseStartupDiagnosticRead));
  const notification = page.locator(".error-notification");
  await expect(notification).toHaveCount(0);

  await page.evaluate(() => {
    const w = window as any;
    const source = w.failure("startup-recovery", "Post-ready recovery failed");
    w.results.get_startup_diagnostics = [{
      id: "startup:post-ready-recovery", code: source.code, scenario: "startupOperationFailed",
      component: "post-ready-recovery", summary: source.message,
      technicalDetail: source.data.technicalDetail, data: source.data }];
    w.emit("sdable-host-diagnostics-changed", null);
    w.releaseStartupDiagnosticRead();
  });
  await expect(notification).toHaveCount(1);
  await expect(notification).toContainText("Post-ready recovery failed");

  const readCount = () => page.evaluate(() => (window as any).calls
    .filter((call: any) => call.command === "get_startup_diagnostics").length);
  const beforeRepeat = await readCount();
  await page.evaluate(() => (window as any).emit("sdable-host-diagnostics-changed", null));
  await expect.poll(readCount).toBeGreaterThan(beforeRepeat);
  await page.evaluate(() => (window as any).command("get_startup_diagnostics"));
  await expect(notification).toHaveCount(1);

  await notification.getByRole("button", { name: "Dismiss error" }).click();
  await page.evaluate(async () => {
    const w = window as any;
    w.emit("sdable-host-diagnostics-changed", null);
    await w.command("get_startup_diagnostics");
  });
  await expect(notification).toHaveCount(0);
});
test("pure MCP fault reaches the application Host diagnostic channel and repeated current snapshots keep one source", async ({ page }) => {
  await page.goto(url);
  await expect.poll(()=>page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==='get_startup_diagnostics').length)).toBeGreaterThan(0);
  await page.evaluate(() => {
    const w=window as any, source=w.failure('tool-source');
    w.results.get_startup_diagnostics=[{id:source.data.errorId,code:source.code,scenario:'agentToolFailed',component:'mcp',summary:source.message,technicalDetail:source.data.technicalDetail,data:source.data}];
    w.emit('sdable-host-diagnostics-changed',null);
  });
  const notification=page.locator('.error-notification');
  await expect(notification).toHaveCount(1);
  await expect(notification).toContainText('Original owner diagnostic');
  await page.evaluate(async()=>{
    const w=window as any;
    await w.command('get_startup_diagnostics');
    w.emit('sdable-host-diagnostics-changed',null);
    window.dispatchEvent(new Event('focus'));
    Object.defineProperty(navigator,'clipboard',{configurable:true,value:{writeText:async(value:string)=>{w.copied=value;}}});
  });
  await expect(notification).toHaveCount(1);
  await notification.getByRole('button',{name:'Copy error details'}).click();
  expect(await page.evaluate(()=>JSON.parse((window as any).copied).errorId)).toBe('tool-source');
  expect(await page.evaluate(()=>(window as any).calls.filter((call:any)=>call.command==='send_agent_message').length)).toBe(0);
  await notification.getByRole('button',{name:'Dismiss error'}).click();
  await page.evaluate(async()=>{
    const w=window as any;
    await w.command('get_startup_diagnostics');
    w.emit('sdable-host-diagnostics-changed',null);
  });
  await expect(notification).toHaveCount(0);
});
test("reading a retained operation receipt stays silent across reload", async ({ page }) => {
  await page.goto(url);
  const readHistory = () => page.evaluate(async () => {
    const w = window as any;
    w.results.list_action_executions = [{ ...w.agentExecution, id: "retained-operation" }];
    return await w.command("list_action_executions", { projectId: "p" });
  });
  const notifications = page.locator(".error-notification");
  expect(await readHistory()).toMatchObject([{ id: "retained-operation", status: "failed" }]);
  await expect(notifications).toHaveCount(0);
  await page.reload();
  expect(await readHistory()).toMatchObject([{ id: "retained-operation", status: "failed" }]);
  await expect(notifications).toHaveCount(0);
});

test("a failed execution receipt stays local while its source failure notifies once", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(async () => {
    const w = window as any;
    const execution = {
      ...w.agentExecution, id: "agent", domain: "session", kind: "agentTurn",
      title: "Agent turn", resultSummary: w.failure("agent-source"),
    };
    w.emit("sdable-action-execution-progress", execution);
    w.failures["independent-agent-result"] = execution.resultSummary;
  });
  const toast = page.locator(".error-notification");
  await expect(toast).toHaveCount(0);
  await page.evaluate(async () => { await (window as any).command("independent-agent-result"); });
  await expect(toast).toHaveCount(1);
  await expect(toast).toContainText("Original owner diagnostic");
  await toast.getByRole("button", { name: "Dismiss error" }).click();
  await expect(toast).toHaveCount(0);
  await page.evaluate(async () => { await (window as any).command("independent-agent-result"); });
  await expect(toast).toHaveCount(0);
});

test("a blocked preparation reports once across the command and notification", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(async () => {
    const w = window as any;
    const preparation = {
      requestId: "preparing", projectId: null, status: "blocked", revision: 1,
      error: { ...w.failure("storage"), message: "Storage preparation failed" },
    };
    w.results.get_startup_preparation = preparation;
    await w.command("get_startup_preparation");
    await w.command("get_startup_preparation");
    w.emit("sdable-storage-preparation", preparation);
  });
  const toast = page.locator(".error-notification");
  await expect(toast).toHaveCount(1);
  await expect(toast).toContainText("Storage preparation failed");
  await expect(page.getByRole("textbox", { name: "Draft", exact: true })).toHaveValue("Keep the draft");
});

test("an exit failure in a successful response still reports its diagnostic", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(async () => {
    const w = window as any;
    w.results.get_app_exit_request = {
      phase: "failed", failures: ["exit failed"],
      diagnostics: [{ ...w.failure("exit"), message: "App exit failed" }],
    };
    await w.command("get_app_exit_request");
  });
  await expect(page.locator(".error-notification")).toContainText("App exit failed");
});
test("new read and subscription failures notify, and independent equal-text failures remain reportable", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(async () => { const w=window as any; w.rejectSubscription=true; await w.subscribe(); w.failures.read=w.failure("read-1"); await w.command("read"); });
  await expect(page.locator(".error-notification")).toHaveCount(2);
  await page.evaluate(async () => { const w=window as any; await w.command("read"); w.failures.read=w.failure("read-2"); await w.command("read"); });
  await expect(page.locator(".error-notification")).toHaveCount(3);
  expect(await page.evaluate(() => (window as any).subscriptionError.data.errorId)).toBe("subscription");
});
test("explicit invalid submission, caught render failure and unhandled operation reach the same outlet", async ({ page }) => {
  await page.goto(url);
  const form = page.getByTestId("form");
  await expect(page.locator(".error-notification")).toHaveCount(0);
  await form.getByRole("button", { name: "Submit", exact: true }).click();
  await expect(page.locator(".error-notification")).toHaveCount(1);
  await expect(form.getByRole("textbox", { name: "Title", exact: false })).toHaveValue("");
  await page.getByRole("button", { name: "Break rendering", exact: true }).click();
  await expect(page.locator(".workspace-error")).toContainText("Broken render");
  await expect(page.locator(".error-notification")).toHaveCount(2);
  await page.evaluate(() => { (window as any).unhandled(); });
  await expect(page.locator(".error-notification")).toHaveCount(3);
  expect(await page.evaluate(() => (window as any).calls.filter((value: any) => value.command === "respond_agent_interaction").length)).toBe(0);
});
test("a new Host history read failure keeps old content and copyable source identity until explicit recovery", async ({ page }) => {
  await page.goto(url + "?diagnostics");
  await page.evaluate(() => {
    const w = window as any;
    w.results.read_host_diagnostics = { source: "hostDiagnostics", cursor: null, start: 0,
      content: '{"data":{"errorId":"old-run-error"}}', discontinuity: false, hasMore: false, error: null };
    Object.defineProperty(navigator, "clipboard", { configurable: true, value: { writeText: async (value: string) => { w.copied = value; } } });
  });
  await page.getByText("Local Host diagnostics", { exact: true }).click();
  const history = page.locator("details").filter({ has: page.locator("summary", { hasText: "Local Host diagnostics" }) });
  await expect(history.locator("pre").first()).toContainText("old-run-error");
  await expect(page.locator(".error-notification")).toHaveCount(0);
  await page.evaluate(() => {
    const w = window as any;
    w.failures.read_host_diagnostics = { code: 90809, message: "Could not read local Host diagnostics",
      data: { errorId: "current-history-read", technicalDetail: "Read permission denied" } };
  });
  await history.getByRole("button", { name: "Refresh", exact: true }).click();
  await expect(page.locator(".error-notification")).toHaveCount(1);
  await expect(history.getByLabel("Code: 90809")).toBeVisible();
  await expect(history.locator("pre").last()).toContainText("old-run-error");
  await history.getByRole("button", { name: "Copy error details" }).click();
  expect(await page.evaluate(() => JSON.parse((window as any).copied).errorId)).toBe("current-history-read");
  await page.locator('.error-notification[data-type="warning"]').getByRole("button", { name: "Dismiss warning" }).click();
  await history.getByRole("button", { name: "Refresh", exact: true }).click();
  await expect(page.locator(".error-notification")).toHaveCount(0);
  await page.evaluate(() => {
    const w = window as any;
    delete w.failures.read_host_diagnostics;
    w.results.read_host_diagnostics.content += '\\n{"data":{"errorId":"another-old-record"}}';
    w.results.read_host_diagnostics.error = "2 panic observations were not saved";
  });
  await history.getByRole("button", { name: "Refresh", exact: true }).click();
  await expect(history.locator(".error-projection")).toHaveCount(0);
  await expect(history.locator("pre")).toContainText("another-old-record");
  await expect(history.getByRole("status")).toContainText("2 panic observations were not saved");
  await expect(page.locator(".error-notification")).toHaveCount(0);
});
test("an initial Host history read failure does not claim an empty history", async ({ page }) => {
  await page.goto(url + "?diagnostics");
  await page.evaluate(() => {
    (window as any).failures.read_host_diagnostics = { code: 90809, message: "Could not read local Host diagnostics",
      data: { errorId: "initial-history-read", technicalDetail: "File unavailable" } };
  });
  await page.getByText("Local Host diagnostics", { exact: true }).click();
  const history = page.locator("details").filter({ has: page.locator("summary", { hasText: "Local Host diagnostics" }) });
  await expect(history.getByRole("button", { name: "Copy error details" })).toBeVisible();
  await expect(history).not.toContainText("No records");
  await expect(page.locator(".error-notification")).toHaveCount(1);
});
test("model discovery is one warning while required project preparation remains an error", async ({ page }) => {
  await page.goto(url);
  await page.evaluate(async () => {
    const fixture = window as any;
    const source = fixture.failure("catalog-warning", "OpenCode model catalog unavailable");
    fixture.failures.refresh_agent_models = source;
    await fixture.command("refresh_agent_models", { adapter: "opencode" });
    fixture.results.get_startup_diagnostics = [
      { id: "catalog-warning", code: source.code, component: "agentModelDiscovery", summary: source.message, data: source.data },
    ];
    fixture.emit("sdable-host-diagnostics-changed", fixture.results.get_startup_diagnostics[0]);
    await fixture.command("get_startup_diagnostics");
    fixture.failures.prepare_project = fixture.failure("blocked-project", "Project storage unavailable");
    await fixture.command("prepare_project", { projectId: "p" });
  });
  const viewport = page.getByRole("region", { name: "Notifications" });
  const warning = viewport.locator('.error-notification[data-type="warning"]');
  const error = viewport.locator('.error-notification[data-type="error"]');
  await expect.poll(async () => (await viewport.boundingBox())?.y).toBe(16);
  await expect(warning).toHaveCount(1);
  await expect(error).toHaveCount(1);
  await expect(warning).toContainText("OpenCode model catalog unavailable");
  await expect(error).toContainText("Project storage unavailable");
  await warning.getByRole("button", { name: "Dismiss warning" }).click();
  await expect(warning).toHaveCount(0);
  await expect(error).toHaveCount(1);
});
