import type React from "react";
import { sdableToolNames, previewBrowserToolNames } from "../../../apps/desktop/src/types/toolNames.generated.ts";
import assert from "node:assert/strict";
import { test } from "vitest";
import { sdableToolLabel, sdableToolLabels } from "../../../apps/desktop/src/i18n/sdableToolLabels.ts";
import { sdableMcpToolArguments, sdableMcpToolName, serializeActivityItem } from "../../../apps/desktop/src/features/chat/activityParts.ts";
import type { SessionMessagePart } from "../../../apps/desktop/src/types/session.ts";

test("all production Sdable tools and registered Web tools have both action labels", () => {
  const names = [...sdableToolNames, ...previewBrowserToolNames];
  assert.equal(new Set(names).size, names.length);
  for (const name of names) {
    assert.ok(Object.hasOwn(sdableToolLabels, name), `Missing label: ${name}`);
    for (const locale of ["zh-CN", "en-US"] as const) {
      const label = sdableToolLabel(locale, name, null);
      assert.ok(label.length > 0);
      assert.ok(!label.includes(name));
    }
  }
});

test("structured MCP identity localizes actions while a historical title remains an unknown identity", () => {
  const part: SessionMessagePart = { id: "call-1", kind: "toolCall", status: "incomplete", text: "", toolName: "mcp.sdable.sdable_connect_preview", arguments: "", argumentsTruncated: false, result: "", resultTruncated: false, actionExecutionId: null };
  const historical = serializeActivityItem(part);
  const identified = serializeActivityItem({ ...part, toolData: { name: "mcp.sdable.sdable_connect_preview", kind: "other" } });
  assert.equal(sdableMcpToolName(historical), null);
  assert.equal(sdableMcpToolName(identified), "sdable_connect_preview");
  const identifiedName = sdableMcpToolName(identified);
  assert.ok(identifiedName);
  assert.equal(sdableToolLabel("zh-CN", identifiedName, identified.arguments), "连接预览");
  assert.equal(sdableMcpToolName(serializeActivityItem({ ...part, toolData: { name: "mcp__sdable__sdable_connect_preview", kind: "other" } })), "sdable_connect_preview");
  assert.equal(historical.toolName, "mcp.sdable.sdable_connect_preview");
  assert.equal(sdableToolLabel("zh-CN", "sdable_future_method", null), "执行任务操作");
  assert.equal(sdableToolLabel("en-US", "constructor", null), "Run a Sdable action");
});

test("native and connection actions work for direct and wrapped arguments", () => {
  assert.equal(sdableToolLabel("zh-CN", "sdable_connect_preview", JSON.stringify({server:"sdable", arguments:{serviceId:"web"}})), "连接预览");
  assert.equal(sdableToolLabel("en-US", "sdable_preview_computer", JSON.stringify({action:"wait",ms:500})), "Wait for preview");
  assert.equal(sdableToolLabel("zh-CN", "sdable_preview_computer", '{"action":'), "操作预览");
  assert.equal(sdableToolLabel("zh-CN", "sdable_read_ready_receipt", null), "查看交付回执");
});

test("real ACP Sdable wrapper supplies identity and exact Ready operation without trusting its display title", () => {
  const part: SessionMessagePart = { id: "ready-submit", kind: "toolCall", status: "complete",
    text: "", toolName: "Untrusted display title", toolData: { kind: "execute" },
    arguments: JSON.stringify({ server: "sdable", tool: "sdable_submit_ready_request",
      arguments: { requestKey: "ready-isolated-1", commitMessage: "fix: isolated Ready", workReport: { authorSummary: "a", verification: "b", unresolvedGaps: "c" } } }),
    argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null };
  const item = serializeActivityItem(part);
  assert.equal(sdableMcpToolName(item), "sdable_submit_ready_request");
  assert.deepEqual(sdableMcpToolArguments(item), { requestKey: "ready-isolated-1", commitMessage: "fix: isolated Ready", workReport: { authorSummary: "a", verification: "b", unresolvedGaps: "c" } });
  const status = serializeActivityItem({ ...part, arguments: JSON.stringify({ server: "sdable", tool: "sdable_read_ready_receipt",
    arguments: { requestKey: "ready-isolated-1", objectiveExecutionId: "implement-change-isolated" } }) });
  assert.deepEqual(sdableMcpToolArguments(status), { requestKey: "ready-isolated-1",
    objectiveExecutionId: "implement-change-isolated" });
  assert.equal(sdableMcpToolName(serializeActivityItem({ ...part, arguments: "{}" })), null);
  assert.equal(sdableMcpToolArguments(serializeActivityItem({ ...part, arguments: "{}" })), null);
});

test("actual activity components render localized headings without protocol names", async () => {
  const { AssistantActivity: Component } = await import("../../../apps/desktop/src/features/chat/AssistantActivity.tsx");
  const AssistantActivity = Component as React.ComponentType<any>;
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { zhCN } = await import("../../../apps/desktop/src/i18n/locales/zh-CN.ts");
  const { enUS } = await import("../../../apps/desktop/src/i18n/locales/en-US.ts");
  for (const [name, zhLabel, enLabel] of [
    ["sdable_list_capabilities", "查看可用能力", "View available capabilities"],
    ["sdable_request_user_input", "请求用户输入", "Request user input"],
    ["sdable_request_form", "请求填写表单", "Request form input"],
    ["sdable_request_url", "请求访问网页", "Request a page visit"],
  ] as const) {
    for (const [copy, label] of [[zhCN, zhLabel], [enUS, enLabel]] as const) {
      const html = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[{id:name,kind:"toolCall",status:"complete",toolName:`mcp.sdable.${name}`,toolData:{name:`mcp.sdable.${name}`,kind:"other"},arguments:null,result:null}]},copy}));
      assert.ok(html.includes(label));
      assert.ok(!html.includes("执行任务操作"));
      assert.ok(!html.includes("Run a Sdable action"));
    }
  }
  const item = {id:"call",kind:"toolCall",status:"incomplete",text:null,toolName:"mcp.sdable.sdable_connect_preview",toolData:{name:"mcp.sdable.sdable_connect_preview",kind:"other"},arguments:null,result:null};
  const zh = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[item]},copy:zhCN}));
  assert.match(zh, /连接预览/);
  assert.match(zh, /assistant-activity__item--static/);
  assert.doesNotMatch(zh, /未完成/);
  assert.ok(!zh.includes("<summary"));
  assert.ok(!zh.includes("sdable_connect_preview"));
  const en = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[item]},copy:enUS}));
  assert.match(en, /Connect preview/);
  assert.ok(!en.includes("sdable_connect_preview"));
  const titleOnly = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[{...item,toolData:null}]},copy:zhCN}));
  assert.ok(titleOnly.includes("mcp.sdable.sdable_connect_preview"));
  assert.ok(!titleOnly.includes("sdable-brand-mark"));
});

test("activity details retain their existing disclosure behavior", async () => {
  const { AssistantActivity: Component } = await import("../../../apps/desktop/src/features/chat/AssistantActivity.tsx");
  const AssistantActivity = Component as React.ComponentType<any>;
  const { createElement } = await import("react");
  const { renderToStaticMarkup } = await import("react-dom/server");
  const { zhCN } = await import("../../../apps/desktop/src/i18n/locales/zh-CN.ts");
  const { enUS } = await import("../../../apps/desktop/src/i18n/locales/en-US.ts");
  const disclosure = { groupOpen: () => true, itemOpen: () => true, setGroupOpen() {}, setItemOpen() {} };
  const item = {id:"call",kind:"toolCall",status:"incomplete",text:null,toolName:"mcp.sdable.sdable_connect_preview",toolData:{name:"mcp.sdable.sdable_connect_preview",kind:"other"},arguments:null,result:null};
  for (const copy of [zhCN, enUS]) {
    const emptyReasoning = {...item,kind:"reasoning",toolName:null,toolData:null,status:"complete",text:"  "};
    assert.equal(renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[emptyReasoning]},copy})), "");
    const thinkTool = {...item,toolName:"Explore repository",toolData:{name:"task",kind:"think"},status:"complete",result:"Task complete"};
    const thinkHtml = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[thinkTool]},copy}));
    assert.match(thinkHtml, /Explore repository/);
    assert.doesNotMatch(thinkHtml, /Task complete/);
    const expandedThink = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[thinkTool]},copy,disclosure}));
    assert.match(expandedThink, /Task complete/);
    assert.ok(!thinkHtml.includes("正在思考"));
    const guardian = {...item,toolName:"Guardian Review",toolData:null,activityKind:"approvalReview",status:"incomplete"};
    const guardianHtml = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[guardian]},copy}));
    assert.match(guardianHtml, copy === zhCN ? /自动审批/ : /Automatic review/);
    assert.match(guardianHtml, /data-activity-icon="shield"/);
    assert.doesNotMatch(guardianHtml, /未完成|Incomplete/);
    const unclassified = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[{...guardian, activityKind:null}]},copy}));
    assert.match(unclassified, /Guardian Review/);
    assert.doesNotMatch(unclassified, /data-activity-icon="shield"/);
  }
  for (const result of ['{"count":0,"ok":false,"value":null,"files":["a.ts","b.ts"]}', '{"error":{"code":90001,"message":"Permission denied"}}', 'partial {', 'null']) {
    const html = renderToStaticMarkup(createElement(AssistantActivity, {args:{items:[{...item,arguments:'{"ref":"catalog"}',result}]},copy:zhCN,disclosure}));
    assert.match(html, /tool-details__fields/);
    assert.match(html, /原始数据/);
    assert.ok(!html.includes("assistant-part-status"));
    assert.ok(!html.includes('class="tool-details__raw" open'));
    if (result.includes('Permission denied')) assert.match(html, /Permission denied/);
    if (result.includes('count')) { assert.match(html, />0</); assert.match(html, />false</); assert.match(html, />null</); }
  }

});
