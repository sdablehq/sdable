import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test, vi } from "vitest";
import { locales } from "../../i18n/locales";
import { changeFixture, changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { CapabilityDecision } from "../../types/projection";
import { capabilityRetainsPendingOperation } from "./changeLifecycle";
import { ChangeLifecycleActions } from "./ChangeLifecycleActions";

const t = locales["zh-CN"];
const recovery: CapabilityDecision = { status: "blocked", reason: "workspaceRecoveryRequired" };

test("恢复命令等待期间保留操作身份，其他能力阻断仍清理", () => {
  expect(capabilityRetainsPendingOperation("resume", recovery)).toBe(true);
  expect(capabilityRetainsPendingOperation("resume", { status: "blocked", reason: "attentionRequired" })).toBe(false);
  expect(capabilityRetainsPendingOperation("resume", { status: "busy", reason: "workspaceRecoveryRequired" })).toBe(false);
  expect(capabilityRetainsPendingOperation("stop", recovery)).toBe(false);
});

test("Running 详情按删除、新会话与运行控制排序", () => {
  const change = changeFixture({ id: "C", projectId: "P", stage: "Running" });
  const runtime = changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } });
  runtime.capabilities.delete = { status: "allowed" };
  const props = { change, runtime, t, draftRunnable: false, pendingOperation: null,
    onDelete: vi.fn(), onStart: vi.fn(), onRecoverStartup: vi.fn(), onNewSession: vi.fn(),
    runningControls: createElement("button", {}, "playback") };
  const detail = renderToStaticMarkup(createElement(ChangeLifecycleActions, props));
  expect(detail.indexOf(t.deleteChange)).toBeLessThan(detail.indexOf(t.newSession));
  expect(detail.indexOf(t.newSession)).toBeLessThan(detail.indexOf("playback"));
  expect(detail).not.toContain(t.resumeChange);
});

test("Cancelled 详情将新建草稿和永久移除分区，创建期间禁用两项操作", () => {
  const change = changeFixture({ id: "C", projectId: "P", stage: "Cancelled" });
  const runtime = changeRuntimeFixture({ state: { stage: "cancelled" } });
  runtime.capabilities.remove = { status: "allowed" };
  const props = { change, runtime, t, draftRunnable: false, pendingOperation: null,
    onDelete: vi.fn(), onCreateDraft: vi.fn(), onStart: vi.fn(), onRecoverStartup: vi.fn() };
  const available = renderToStaticMarkup(createElement(ChangeLifecycleActions, props));
  expect(available).toContain(t.createDraftFromCancelledPlan);
  expect(available.indexOf(t.removeChange)).toBeLessThan(available.indexOf(t.createDraftFromCancelledPlan));
  const busy = renderToStaticMarkup(createElement(ChangeLifecycleActions, { ...props, creatingDraft: true }));
  expect(busy).toContain(t.creatingDraftFromCancelledPlan);
  expect(busy.match(/disabled=""/g)).toHaveLength(2);
  const done = renderToStaticMarkup(createElement(ChangeLifecycleActions, { ...props, runtime: changeRuntimeFixture({ state: { stage: "done" } }) }));
  expect(done).toBe("");
});
