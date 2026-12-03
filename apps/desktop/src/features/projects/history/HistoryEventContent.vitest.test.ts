import { expect, test } from "vitest";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { HistoryEventContent } from "./HistoryEventContent";
import type { ActionExecution } from "../../../types/action";
import type { HistoryEvent } from "../../../types/history";
import { settledEvent } from "./HistoryEventContent.fixture";

const execution: ActionExecution = {
  id: "save:original", sourceCommandId: "command:original", projectId: "project", changeId: "change",
  domain: "change", actor: { kind: "human" }, kind: "defineChange", title: "原保存", presentation: "inline",
  status: "failed", startedAtMs: 100, updatedAtMs: 900, deadlineAtMs: 1000, revision: 8,
  resultSourceTurnId: null, recoverable: true, confirmationBasis: "proposal:original", materialBasis: "commit:original",
  steps: [
    { key: "prepareWorkspace", status: "completed", dependsOn: [], detail: "原准备已经完成", startedAtMs: 100, finishedAtMs: 300 },
    { key: "validate", status: "failed", dependsOn: ["prepareWorkspace"], detail: "原严格校验失败", startedAtMs: 500, finishedAtMs: 900 },
  ], outputs: [], nextAction: { key: "resume", label: "禁止从历史恢复", enabled: true },
};
const event: HistoryEvent = {
  eventId: "history:before", projectId: "project", changeId: "change", sequence: 12, historyVersion: 1,
  kind: "actionObservationPreserved", schemaVersion: 1, source: { kind: "action", executionId: execution.id, revision: 9 },
  occurredAtMs: 950, recordedAtMs: 950, applicability: "historical",
  data: { kind: "actionObservationPreserved", execution },
};
const render = (value = event) => renderToStaticMarkup(createElement(HistoryEventContent, { event: value, locale: "zh-CN", onRetry: () => {} }));

test("恢复前观察使用原步骤与诊断，只读历史不提供原恢复命令", () => {
  const html = render();
  expect(html).toContain("恢复前的执行记录");
  expect(html).toContain('data-execution-id="save:original"');
  expect(html).toContain("准备方案工作区");
  expect(html).toContain("已完成");
  expect(html).toContain("步骤耗时 0.2秒");
  expect(html).toContain("原严格校验失败");
  expect(html).toContain("command:original");
  expect(html).toContain("proposal:original");
  expect(html).toContain("commit:original");
  expect(html).toContain("不作为当前有效决定");
  expect(html).not.toContain("禁止从历史恢复");
  expect(html).not.toContain("plan-confirmation-card");
});

test("历史记录身份不匹配时不把其他执行正文展示为本次观察", () => {
  const html = render({ ...event, source: { kind: "action", executionId: "other" } });
  expect(html).toContain("历史事件材料结构无效");
  expect(html).not.toContain("原严格校验失败");
});

test("正式 v1 事件保留结算原文与来源身份", () => {
  const html = render(settledEvent);
  expect(html).toContain("仅含结算摘要");
  expect(html).toContain(settledEvent.source.executionId);
  expect(html).toContain("completed");
  expect(html).not.toContain("不支持的历史事件");
});

test.each([2, 3, 4, 99])("不受支持的 v%s 不猜测正文，保留失败和重读入口", schemaVersion => {
  const html = render({ ...settledEvent, schemaVersion });
  expect(html).toContain("不支持的历史事件结构或版本");
  expect(html).toContain("重试读取");
  expect(html).not.toContain("仅含结算摘要");
});

test("当前版本仍拒绝 kind 不一致及其他执行的结算材料", () => {
  expect(render({ ...settledEvent, kind: "actionStarted" })).toContain("不支持的历史事件结构或版本");
  const html = render({ ...settledEvent, source: { kind: "action", executionId: "other" } });
  expect(html).toContain("历史事件材料结构无效");
  expect(html).toContain("重试读取");
  expect(html).not.toContain("仅含结算摘要");
});
