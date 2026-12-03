import assert from "node:assert/strict";
import { test } from "vitest";
import { mcpToolResult } from "../../../apps/desktop/sidecars/mcp/mcp-tool-result.ts";
import { projectEvent } from "../../../apps/desktop/src/features/chat/presentation/projectEvent.ts";
import { sdableToolLabel } from "../../../apps/desktop/src/i18n/sdableToolLabels.ts";
import { required } from "../../fixtures/assertions.ts";

test("batch item errors retain successful results through MCP without leaking transport hints", () => {
  const items = [{requestIndex:0,status:"ok",result:{content:"原文"}},{requestIndex:1,status:"error",error:"stale"}];
  const result = mcpToolResult({isError:true,message:"Some items refused",data:{items,nextRequestIndex:null}});
  assert.equal(result.isError,true);
  assert.deepEqual(required(required(result.structuredContent).data as { items: unknown }).items,items);
  assert.ok(!JSON.stringify(result).includes("_mcpIsError"));
  assert.equal(mcpToolResult({isError:false,message:"Batch read",data:{items:items.slice(0,1)}}).isError,false);
  assert.throws(() => mcpToolResult({_mcpIsError:"true"}), /Invalid Sdable tool outcome/);
});

test("multiple batch image originals retain order and mapping alongside structured results", () => {
  const result = mcpToolResult({isError:false,message:"Batch read",data:{items:[{ref:"a"},{ref:"b"}]},content:[
    {type:"text",text:"requestIndex=0 ref=a"},{type:"image",mimeType:"image/png",data:"AQID"},
    {type:"text",text:"requestIndex=1 ref=b"},{type:"image",mimeType:"image/png",data:"BAUG"},
  ]});
  assert.deepEqual(result.content.map(c=>c.type),["text","text","image","text","image"]);
  assert.deepEqual(result.structuredContent,{message:"Batch read",data:{items:[{ref:"a"},{ref:"b"}]}});
});

test("single and batch context reads share ordinary activity grouping and localized labels", () => {
  const parts = ["sdable_read_context","sdable_read_context_batch"].map((name,index)=>({id:String(index),kind:"toolCall" as const,status:"complete" as const,text:"",toolName:`Read ${name}`,toolData:{name:`mcp.sdable.${name}`,kind:"read" as const},arguments:null,result:null,actionExecutionId:null,argumentsTruncated:false,resultTruncated:false}));
  const groups=projectEvent({eventId:"assistant:one",kind:"assistantMessage",sequence:1,content:"",parts},undefined,"codex").groups;
  assert.equal(groups.length,1); assert.equal(required(groups[0]).kind,"agentActivity");
  assert.equal(sdableToolLabel("zh-CN","sdable_read_context_batch",null),"批量读取任务上下文");
  assert.equal(sdableToolLabel("en-US","sdable_read_context_batch",null),"Read task context in batches");
});
