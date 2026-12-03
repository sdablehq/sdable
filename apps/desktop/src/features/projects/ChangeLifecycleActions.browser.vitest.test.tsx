import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { locales } from "../../i18n/locales";
import { ChangeLifecycleActions } from "./ChangeLifecycleActions";

const host = document.createElement("div");
document.body.append(host);
beforeEach(() => { document.body.append(host);  });
afterEach(async () => { await cleanupReact(); });

test("Draft 恢复启动按钮请求原启动边界，Running 仅保留播放入口", async () => {
  const t = locales["zh-CN"];
  const draft = changeFixture({ id: "draft", projectId: "p", stage: "Draft" });
  const running = changeFixture({ id: "running", projectId: "p", stage: "Running" });
  const onStart = vi.fn();
  const onRecoverStartup = vi.fn();
  const onPlay = vi.fn();
  const draftRuntime = changeRuntimeFixture({ state: { stage: "draft", activity: "recoverableStartup" } });
  draftRuntime.capabilities.approveAndRun = { status: "allowed" };
  const runningRuntime = changeRuntimeFixture({ state: { stage: "running", activity: { kind: "recoverableStartup" }, attention: null, notices: [] } });
  const props = { t, draftRunnable: false, pendingOperation: null, onStart, onRecoverStartup };
  (await renderReact(<ChangeLifecycleActions {...props} change={draft} runtime={draftRuntime} />, { container: host! }));
  const recovery = page.getByRole("button", { name: "恢复启动", exact: true });
  await expect.element(recovery).toBeEnabled();
  await recovery.click();
  expect(onRecoverStartup).toHaveBeenCalledOnce();
  expect(onStart).not.toHaveBeenCalled();

  (await renderReact(<ChangeLifecycleActions {...props} change={running} runtime={runningRuntime}
    runningControls={<button onClick={onPlay}>{t.workRoundPlay}</button>} />, { container: host! }));
  const buttons = Array.from(host.querySelectorAll("button"));
  expect(buttons.map(button => button.textContent)).toEqual([t.workRoundPlay]);
  await userEvent.click(buttons[0]!);
  expect(onPlay).toHaveBeenCalledOnce();
  expect(onRecoverStartup).toHaveBeenCalledOnce();
});

test("Draft 缺少当前方案时启动入口置灰并说明原因", async () => {
  const t = locales["zh-CN"];
  const draft = changeFixture({ id: "draft", projectId: "p", stage: "Draft" });
  const runtime = changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } });
  runtime.capabilities.approveAndRun = { status: "allowed" };
  const onStart = vi.fn();
  await renderReact(<ChangeLifecycleActions change={draft} runtime={runtime} t={t} draftRunnable={false}
    pendingOperation={null} onStart={onStart} onRecoverStartup={vi.fn()} />, { container: host! });
  const start = page.getByRole("button", { name: t.startChange, exact: true });
  await expect.element(start).toBeDisabled();
  expect(start.element().getAttribute("title")).toBe(t.draftStartNeedsPlan);
});
test("Cancelled 的新建草稿按钮发起一次创建，等待期间禁止再次提交", async () => {
  const t = locales["zh-CN"];
  const change = changeFixture({ id: "cancelled", projectId: "p", stage: "Cancelled" });
  const runtime = changeRuntimeFixture({ state: { stage: "cancelled" } });
  runtime.capabilities.remove = { status: "allowed" };
  const onCreateDraft = vi.fn();
  const props = { change, runtime, t, draftRunnable: false, pendingOperation: null,
    onCreateDraft, onDelete: vi.fn(), onStart: vi.fn(), onRecoverStartup: vi.fn() };
  (await renderReact(<ChangeLifecycleActions {...props} />, { container: host! }));
  const create = page.getByRole("button", { name: t.createDraftFromCancelledPlan, exact: true });
  await create.click();
  expect(onCreateDraft).toHaveBeenCalledOnce();
  (await renderReact(<ChangeLifecycleActions {...props} creatingDraft />, { container: host! }));
  await expect.element(page.getByRole("button", { name: t.creatingDraftFromCancelledPlan, exact: true })).toBeDisabled();
  await expect.element(page.getByRole("button", { name: t.removeChange, exact: true })).toBeDisabled();
});
