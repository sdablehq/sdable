import { expect, test } from "vitest";
import { errorPresentation } from "./errors.ts";

function fields(wait: Record<string, unknown>, nested = false) {
  const data = { context: { gitWriteWait: wait } };
  return errorPresentation({ code: 90904, message: "busy", data: nested ? { causes: [{ code: 90904, message: "busy", data }] } : data }, "失败", "zh-CN").gitWriteWait;
}

test("Git busy projects actual identity, scope and settled waiting facts through causes", () => {
  const values = fields({ kind: "lease", owner: { projectId: "p1", commandId: "c1" }, projectId: "p1", changeId: "change1", operation: "sync", step: "merge", scope: "/repo/.git", heldForMs: 125, queuePosition: 2, deadlineMs: 0, reason: "deadline" }, true);
  expect(values).toEqual([
    { label: "占用类型", value: "短暂占用" }, { label: "原占用者", value: "p1 / c1" },
    { label: "项目", value: "p1" }, { label: "Change", value: "change1" },
    { label: "操作", value: "sync" }, { label: "步骤", value: "merge" },
    { label: "范围", value: "/repo/.git" }, { label: "已持有时间", value: "125 ms" },
    { label: "占用开始时间（本地）", value: "未知" },
    { label: "报告时队列位置", value: "2" }, { label: "报告时剩余期限", value: "0 ms" },
    { label: "截止时间（本地）", value: "未知" },
    { label: "原因", value: "等待期限已到" }, { label: "恢复入口", value: "不适用" },
  ]);
});

test("persistent receipt retains recovery responsibility and missing facts remain unknown", () => {
  const values = fields({ kind: "receipt", reason: "receiptRecoveryRequired", recovery: { action: "resumeOrAbandonOriginalReceipt" } });
  expect(values).toContainEqual({ label: "占用类型", value: "持久回执" });
  expect(values).toContainEqual({ label: "恢复入口", value: "由原占用者恢复或放弃原回执" });
  expect(values).toContainEqual({ label: "Change", value: "未知" });
  expect(values).toContainEqual({ label: "原占用者", value: "未知 / 未知" });
  expect(fields({ reason: "cancelled", heldForMs: -1, queuePosition: 0 })).toContainEqual({ label: "原因", value: "等待已取消" });
  expect(fields({ heldForMs: -1 })).toContainEqual({ label: "已持有时间", value: "未知" });
  expect(errorPresentation({ code: 90904, message: "busy", data: null }, "失败").gitWriteWait).toBeUndefined();
});

 test("absolute deadline and supplied recovery commands retain their actual meaning", () => {
  const deadlineAtUnixMs = 1793608120000;
  const values = fields({ kind: "receipt", deadlineAtUnixMs, recovery: { action: "resumeOrAbandonOriginalReceipt", inspectCommand: "get_change_execution_recovery", recoverCommand: "recover_change_execution" } });
  expect(values).toContainEqual({ label: "截止时间（本地）", value: new Date(deadlineAtUnixMs).toLocaleString("zh-CN") });
  expect(values).toContainEqual({ label: "查询恢复状态", value: "get_change_execution_recovery" });
  expect(values).toContainEqual({ label: "执行恢复", value: "recover_change_execution" });
});
