import type React from "react";
import assert from "node:assert/strict";
import { test } from "vitest";
import { serializeActivityItem } from "../../../apps/desktop/src/features/chat/activityParts.ts";
import { projectEvent } from "../../../apps/desktop/src/features/chat/presentation/projectEvent.ts";
import type { PresentedGroup } from "../../../apps/desktop/src/features/chat/presentation/contract.ts";
import type { SessionMessagePart, SessionMessagePartStatus } from "../../../apps/desktop/src/types/session.ts";

const tool = (id: string, status: SessionMessagePartStatus = "complete", toolName = "mcp.sdable.sdable_read_context"): SessionMessagePart => ({ id, kind: "toolCall", status, toolName, toolData: toolName.startsWith("mcp.") ? { name: toolName, kind: "read" } : null, text: "", arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
const plan = (id: string, ids: string[], closed = false): SessionMessagePart => ({ id, kind: "plan", status: closed ? "complete" : "running", toolName: null, text: "", arguments: JSON.stringify({ entries: [{ content: "检查窗口行为", priority: "high", status: closed ? "completed" : "in_progress" }], toolCallIds: ids, closed }), argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null });
const groupsFor = (parts: SessionMessagePart[]): PresentedGroup[] => projectEvent({eventId:"assistant:one",kind:"assistantMessage",sequence:1,content:"",parts},undefined,"codex").groups;
const planData = (): unknown => {
  const value = plan("p",[]).arguments;
  assert.ok(value);
  return JSON.parse(value);
};

test("plan membership survives replacement, late errors and replay without swallowing prose or non-MCP tools", () => {
  const parts = [tool("before"), plan("plan-1", ["inside", "terminal"] , true), tool("inside", "incomplete"), {...tool("prose"), kind:"text" as const, toolName:null, toolData:null, text:"说明"}, tool("terminal", "complete", "Terminal"), tool("outside"), plan("plan-2", ["second"]), tool("second", "running")];
  const groups = groupsFor(JSON.parse(JSON.stringify(parts)));
  const plans = groups.filter((g): g is Extract<PresentedGroup, {kind:"planActivity"}> => g.kind === "planActivity");
  assert.deepEqual(plans.map(g => g.items.map(i => i.id)), [["inside"], ["second"]]);
  assert.ok(plans[0]?.items[0]);
  assert.equal(plans[0].items[0].status, "incomplete");
  assert.ok(groups.some(g => g.kind === "part" && g.part.id === "prose"));
  const others = groups.flatMap(g => g.kind === "agentActivity" ? g.items : []);
  assert.deepEqual(others.map(i => i.id), ["before", "terminal", "outside"]);
});

test("historical plans do not infer membership and late MCP metadata uses retained identity", () => {
  assert.equal(groupsFor([{...plan("legacy", []),text:"[x] done",arguments:null},tool("unowned")])[0]?.kind, "part");
  const groups = groupsFor([plan("p",["late-title"]), {...tool("late-title", "complete", "provider label"), arguments:JSON.stringify({server:"sdable",tool:"sdable_read_context"})}]);
  assert.equal(groups.length, 1);
  const group = groups[0];
  assert.ok(group?.kind === "planActivity" && group.items[0]);
  assert.equal(group.items[0].id, "late-title");
});

test("plan keeps ended incomplete diagnostics in neutral collapsed activity and leaves running items separate", async () => {
  const { AssistantPlanActivity: Component } = await import("../../../apps/desktop/src/features/chat/AssistantPlanActivity.tsx");
  const AssistantPlanActivity = Component as React.ComponentType<any>;
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { zhCN } = await import("../../../apps/desktop/src/i18n/locales/zh-CN.ts");
  const error = `failure-start${"诊断".repeat(10000)}failure-end`;
  const failed = serializeActivityItem({...tool("failure","incomplete"),result:error});
  const running = serializeActivityItem({...tool("running","running","Running task"),result:"Current execution"});
  const html = renderToStaticMarkup(createElement(AssistantPlanActivity, {planLabel:"计划",copy:zhCN,args:{plan:planData(), items:[serializeActivityItem(tool("ok")),failed,running]}}));
  assert.ok(!html.includes(error));
  assert.doesNotMatch(html, /未完成|Incomplete/);
  assert.doesNotMatch(html, /assistant-activity__failure/);
  assert.doesNotMatch(html, /<details[^>]*open=""/);
  assert.ok(html.includes("Running task"));
  assert.ok(!html.includes("Current execution"));
  assert.ok(html.includes('data-active="true"'));
  assert.ok(!html.includes("验证通过"));
  assert.match(html, /<strong>检查窗口行为<\/strong>/);
  const disclosure = { groupOpen: () => true, itemOpen: () => true, setGroupOpen() {}, setItemOpen() {} };
  const expanded = renderToStaticMarkup(createElement(AssistantPlanActivity, {planLabel:"计划",copy:zhCN,disclosure,args:{plan:planData(),items:[failed,running]}}));
  assert.ok(expanded.includes(error));
  assert.ok(expanded.includes("Current execution"));
  assert.ok(expanded.includes("sdable_read_context"));
  assert.match(expanded, /原始状态<\/h4><pre>incomplete<\/pre>/);
  assert.match(expanded, /原始状态<\/h4><pre>running<\/pre>/);
  assert.doesNotMatch(expanded, /assistant-activity__failure/);
  const approved = serializeActivityItem({...tool("approval"),activityKind:"approvalReview",result:"approved"});
  const reviewed = renderToStaticMarkup(createElement(AssistantPlanActivity, {planLabel:"计划",copy:zhCN,disclosure,args:{plan:planData(),items:[approved]}}));
  assert.ok(reviewed.includes("检查窗口行为"));
  assert.ok(reviewed.includes("assistant-activity"));
  assert.ok(reviewed.includes("approved"));

});
