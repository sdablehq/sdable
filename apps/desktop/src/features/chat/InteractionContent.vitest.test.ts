import assert from "node:assert/strict";
import {test} from "vitest";
import {createElement} from "react";
import {renderToStaticMarkup} from "react-dom/server";
import {BusinessInteraction,InteractionHistory} from "./InteractionContent";
import type {AgentInteractionRequest} from "../../types/agentInteraction";
const request: AgentInteractionRequest = {requestId:"question",sessionId:"source",turnId:"origin",revision:0,presentation:"blocker",processed:false,
 payload:{kind:"url",arguments:{message:"Review the request.",url:"https://example.com/reference"}}};
test("历史结果默认保留标题，实时卡可显式省略",()=>{
 const item={...request,processed:true,historyText:"已保存"};
 assert.match(renderToStaticMarkup(createElement(InteractionHistory,{request:item,locale:"zh-CN"})),/已保存结果/);
 assert.doesNotMatch(renderToStaticMarkup(createElement(InteractionHistory,{request:item,locale:"zh-CN",hideResultTitle:true})),/已保存结果/);
});

test("Definition adoption requires an actionable exact proposal; historical contents remain readable", () => {
 const proposal = {description:"Proposed description",documents:{proposal:"Proposal text",design:"Design text",tasks:"Task text",specs:[]},actionable:true,unavailableReason:null};
 for (const unavailable of ["none","stale","processed"] as const) {
  const definition:AgentInteractionRequest={...request,processed:unavailable==="processed",payload:{kind:"definitionRevision",arguments:{proposalRevision:2,proposalFingerprint:"exact",submissionFingerprint:"submission"}},definitionProposal:{...proposal,actionable:unavailable!=="stale"}};
  const html=renderToStaticMarkup(createElement(BusinessInteraction,{request:definition,locale:"zh-CN",onRespond:async()=>{}}));
  const buttons=[...html.matchAll(/<button\b[^>]*>确认采纳<\/button>/g)].map(match=>match[0]);
  assert.equal(buttons.length,1);
  assert.doesNotMatch(html,/确认采纳并继续/);
  assert.equal(buttons[0]!.includes("disabled"),unavailable!=="none");
 }
 const history=renderToStaticMarkup(createElement(InteractionHistory,{request:{...request,processed:true,historyText:"已拒绝",payload:{kind:"definitionRevision",arguments:{proposalRevision:2,proposalFingerprint:"exact",submissionFingerprint:"submission"}},definitionProposal:{description:proposal.description,actionable:false,unavailableReason:null}},locale:"zh-CN"}));
 for(const text of ["已拒绝","Proposed description"]) assert.ok(history.includes(text));
 assert.doesNotMatch(history,/确认采纳|仅重试接续/);
});

test("旧提案只能证明未采纳时保留原决定的精度", () => {
  const item: AgentInteractionRequest = {
    ...request, processed: true, historyText: "Ignored without answering.",
    payload: { kind: "definitionRevision", arguments: { proposalRevision: 1, proposalFingerprint: "exact", submissionFingerprint: "submission" } },
    definitionProposal: { decision: "notAdopted", actionable: false, unavailableReason: null },
  };
  const html = renderToStaticMarkup(createElement(InteractionHistory, { request: item, locale: "zh-CN" }));
  assert.match(html, /未采纳/);
  assert.doesNotMatch(html, /已忽略|已拒绝|Ignored without answering/);
});
