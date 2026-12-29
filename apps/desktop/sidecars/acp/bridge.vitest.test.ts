import { createServer } from "node:http";
import { expect, test } from "vitest";
import { mkdtemp, mkdir, writeFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { spawn } from "node:child_process";
import { once } from "node:events";
import { Peer } from "./wire.ts";
import { CodexFacts } from "./codex-facts.ts";

test("closing an active session discards the in-flight hook response", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-acp-close-"));
  const entry = join(directory, "fake.mjs");
  await writeFile(entry, `import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', async line => {
  const r = JSON.parse(line);
  let result = {};
  if (r.method === 'session/prompt') {
    const hook = await fetch(process.env.SDABLE_ACP_ENDPOINT + '/notifications', {
      method: 'POST', headers: { authorization: 'Bearer ' + process.env.SDABLE_ACP_TOKEN },
      body: JSON.stringify({ session_id: r.params.sessionId, hook_event_name: 'PostToolUse' })
    });
    result = { stopReason: 'cancelled', hook: await hook.json() };
  }
  process.stdout.write(JSON.stringify({jsonrpc:'2.0', id:r.id, result}) + '\\n');
});`);
  let received!: (id: string) => void;
  const request = new Promise<string>(resolve => { received = resolve; });
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "claude", entry], process.env, message => {
    if (message.method === "_sdable/notifications") received(message.id);
  });
  try {
    const sessionId = "closing";
    const prompt = peer.request("session/prompt", { sessionId, prompt: [],
      _meta: { "sdable.com/notifications": { version: 1, token: "bound" } } });
    const id = await request;
    await peer.request("session/close", { sessionId });
    peer.write({ jsonrpc: "2.0", id, result: { instructions: "stale" } });
    expect((await prompt).hook).toEqual({});
  } finally {
    peer.close();
    await rm(directory, { recursive: true, force: true });
  }
});

for (const provider of ["codex", "claude"]) test(`${provider} without the native hook contract keeps ordinary prompts and refuses steering`, async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-acp-contract-"));
  const entry = join(directory, "fake.mjs");
  await writeFile(entry, `import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line); const result=r.method==='initialize'?{_meta:{steering:{supported:true}}}:r.method==='session/prompt'?{stopReason:'end_turn'}:{};
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\\n');
});`);
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), provider, entry], process.env, () => {});
  try {
    expect((await peer.request("initialize", {}))._meta.steering.supported).toBe(false);
    await expect(peer.request("_session/steering", { sessionId: "session", prompt: [] })).rejects.toThrow("capability is unavailable");
    expect(await peer.request("session/prompt", { sessionId: "session", prompt: [] })).toEqual({ stopReason: "end_turn" });
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) {
      const closed = once(peer.child, "exit"); peer.close(); await closed;
    }
    await rm(directory, { recursive: true, force: true });
  }
});

test("managed Codex bridge replays the exact prompt claim for its native items", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-claim-replay-"));
  const entry = join(directory, "fake.mjs");
  await writeFile(entry, `import {createInterface} from 'node:readline';
const emit=message=>process.stdout.write(JSON.stringify(message)+'\\n');
const native=async(message,request)=>{const r=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/native',{method:'POST',headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN},body:JSON.stringify({message,request})});if(!r.ok)throw Error(await r.text());return r.json();};
const chunk=(sessionUpdate,messageId,text)=>emit({jsonrpc:'2.0',method:'session/update',params:{sessionId:'s',update:{sessionUpdate,messageId,content:{type:'text',text}}}});
createInterface({input:process.stdin}).on('line', async line=>{
 const r=JSON.parse(line);
 if(r.method==='initialize'){emit({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/codex-acp',version:'fixture'},agentCapabilities:{}}});return;}
 if(r.method==='session/prompt'){
  await native({method:'turn/started',params:{threadId:'s',turn:{id:'t'}}},{method:'turn/start'});
  await native({method:'item/started',params:{threadId:'s',turnId:'t',item:{id:'opening',type:'userMessage',clientId:null}}});
  await native({method:'item/started',params:{threadId:'s',turnId:'t',item:{id:'steered',type:'userMessage',clientId:'client-2'}}});
  await native({method:'item/completed',params:{threadId:'s',turnId:'t',item:{id:'reply',type:'agentMessage'}}});
  chunk('agent_message_chunk','reply','live answer');
  emit({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn'}});return;
 }
 if(r.method==='session/load'){
  chunk('user_message_chunk','opening','opening body');
  chunk('user_message_chunk','steered','steered body');
  chunk('agent_message_chunk','reply','replayed answer');
  emit({jsonrpc:'2.0',id:r.id,result:{}});return;
 }
 emit({jsonrpc:'2.0',id:r.id,result:{}});
});`);
  const output: any[] = [];
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "codex", entry], process.env, message => output.push(message));
  const claim = { version: 1, sessionId: "core", turnId: "turn", userEventId: "user:turn",
    display: { kind: "userMessage", source: "composer", displayText: null, imageCount: 0 } };
  try {
    await peer.request("session/prompt", { sessionId: "s", prompt: [{ type: "text", text: "opening body" }],
      _meta: { "sdable.com/input-claim": claim, "sdable.com/native-facts": { version: 1, requestId: "prompt-1" } } });
    await peer.request("session/load", { sessionId: "s", cwd: directory, mcpServers: [] });
    const updates = output.filter(message => message.method === "session/update").map(message => message.params.update);
    const live = updates.find(update => update.sessionUpdate === "agent_message_chunk" && update.content?.text === "live answer");
    expect(live._meta["sdable.com/input-claim"]).toEqual(claim);
    const replayed = updates.filter(update => ["user_message_chunk", "agent_message_chunk"].includes(update.sessionUpdate)
      && !["live answer", undefined].includes(update.content?.text));
    expect(replayed.find(update => update.content?.text === "opening body")._meta["sdable.com/input-claim"]).toEqual(claim);
    expect(replayed.find(update => update.content?.text === "steered body")._meta?.["sdable.com/input-claim"]).toBeUndefined();
    expect(replayed.find(update => update.content?.text === "replayed answer")._meta["sdable.com/input-claim"]).toEqual(claim);
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});

test("managed Claude bridge delivers the turn supplement through the native prompt hook", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-acp-supplement-"));
  const entry = join(directory, "fake.mjs");
  await writeFile(entry, `import {createInterface} from 'node:readline';
const send=message=>process.stdout.write(JSON.stringify(message)+'\\n');
createInterface({input:process.stdin}).on('line', async line => {
 const r=JSON.parse(line);
 if(r.method==='initialize'){send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.106.0'},agentCapabilities:{}}});return;}
 if(r.method==='session/new'){send({jsonrpc:'2.0',id:r.id,result:{sessionId:'s'}});return;}
 if(r.method==='session/prompt'){
  const prompt=r.params.prompt.map(block=>block.type==='text'?block.text:'').join('');
  const response=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/turn-instructions',{
   method:'POST',headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN,'content-type':'application/json'},
   body:JSON.stringify({hook_event_name:'UserPromptSubmit',session_id:'s',prompt})});
  const hook=await response.json();
  send({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn',received:r.params.prompt,additionalContext:hook.hookSpecificOutput?.additionalContext}});
  return;
 }
 send({jsonrpc:'2.0',id:r.id,result:{}});
});`);
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "claude", entry], process.env, () => {});
  try {
    const initialized = await peer.request("initialize", {});
    expect(initialized._meta["sdable.com/turn-supplement"]).toBeUndefined();
    await peer.request("session/new", { cwd: directory, mcpServers: [] });
    const prompt = await peer.request("session/prompt", { sessionId: "s", prompt: [{ type: "text", text: "user body" }],
      _meta: {
        "sdable.com/input-claim": { version: 1, sessionId: "core", turnId: "turn", userEventId: "user:turn", display: { kind: "userMessage", source: "composer", displayText: null, imageCount: 0 } },
        "sdable.com/turn-supplement": { version: 1, instructions: "hidden instruction", context: { scope: "session" } },
      } });
    expect(prompt.received).toEqual([{ type: "text", text: "user body" }]);
    expect(prompt.additionalContext).toBe('hidden instruction\n\n{"scope":"session"}');
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) {
      const closed = once(peer.child, "exit"); peer.close(); await closed;
    }
    await rm(directory, { recursive: true, force: true });
  }
});

test("managed Codex bridge publishes native channels once and retains unrelated upstream diagnostics", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-reasoning-bridge-"));
  const entry = join(directory, "fake.mjs");
  await writeFile(entry, `import {createInterface} from 'node:readline';
const emit=message=>process.stdout.write(JSON.stringify(message)+'\\n');
const native=async(message,request)=>{const r=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/native',{method:'POST',headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN},body:JSON.stringify({message,request})});if(!r.ok)throw Error(await r.text());return r.json();};
createInterface({input:process.stdin}).on('line', async line=>{
 const r=JSON.parse(line); if(r.method==='session/prompt') {
  const carriers=[];
  for(const [method,params] of [['turn/started',{turn:{id:'t'}}],['item/started',{item:{id:'i',type:'reasoning'}}],['item/reasoning/summaryTextDelta',{itemId:'i',summaryIndex:0,delta:'Summary'}],['item/reasoning/textDelta',{itemId:'i',contentIndex:0,delta:'Raw'}],['item/reasoning/summaryTextDelta',{itemId:'i',summaryIndex:1,delta:'Second'}],['item/reasoning/textDelta',{itemId:'i',contentIndex:1,delta:'Later'}],['item/completed',{item:{id:'i',type:'reasoning',summary:['Summary full','Second full'],content:['Raw full','Later full']}}]]) carriers.push(...(await native({method,params:{threadId:'s',turnId:'t',...params}})).reasoning);
  await new Promise(resolve=>setTimeout(resolve,20));
  emit({jsonrpc:'2.0',method:'session/update',params:{sessionId:'s',update:{sessionUpdate:'tool_call',toolCallId:'earlier-tool',title:'Earlier native tool'}}});
  for(const carrier of carriers) emit({jsonrpc:'2.0',method:'session/update',params:{sessionId:'s',update:{sessionUpdate:'agent_thought_chunk',messageId:carrier.itemId,content:{type:'text',text:carrier.delta}}}});
  for(const id of ['i','diagnostic']) emit({jsonrpc:'2.0',method:'session/update',params:{sessionId:'s',update:{sessionUpdate:'agent_thought_chunk',messageId:id,content:{type:'text',text:'upstream'}}}});
 }
 emit({jsonrpc:'2.0',id:r.id,result:r.method==='session/prompt'?{stopReason:'end_turn'}:{}});
});`);
  const output: any[] = [];
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "codex", entry], process.env, message => output.push(message));
  try {
    await peer.request("session/prompt", { sessionId: "s", prompt: [] });
    expect(output.filter(p => ["tool_call", "agent_thought_chunk"].includes(p.params?.update.sessionUpdate))[0].params.update.toolCallId).toBe("earlier-tool");
    const thoughts = output.filter(p => p.params?.update.sessionUpdate === "agent_thought_chunk").map(p => p.params.update);
    expect(thoughts.map(p => p.content.text)).toEqual(["Summary", "Raw", "\n\nSecond", "\n\nLater", "\n\n full", "\n\n full", "\n\n full", "\n\n full", "upstream"]);
    expect(thoughts.slice(0, 8).map(p => p._meta.sdable.reasoning.kind)).toEqual(["summary", "raw", "summary", "raw", "summary", "summary", "raw", "raw"]);
    expect(thoughts.at(-1).messageId).toBe("diagnostic");
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});

test("native transport sends normalized reasoning and retains exact automatic review events", async () => {
  const observed: any[] = [];
  const facts = new CodexFacts(() => {});
  const server = createServer(async (request, response) => {
    let body = "";
    for await (const bytes of request) body += bytes;
    const packet = JSON.parse(body);
    observed.push(packet.message);
    response.end(JSON.stringify({ reasoning: facts.observe(packet) }));
  });
  await once(server.listen(0, "127.0.0.1"), "listening");
  const address = server.address();
  if (!address || typeof address === "string") throw new Error("Missing observer address");
  const directory = await mkdtemp(join(tmpdir(), "sdable-native-separator-"));
  const entry = join(directory, "native.mjs");
  const action = { type: "networkAccess", target: "example.test:443", host: "example.test" };
  const reviewStart = { threadId: "s", turnId: "t", reviewId: "review-1", targetItemId: null,
    action, review: { status: "inProgress" } };
  const reviewEnd = { ...reviewStart, review: { status: "timedOut", rationale: "Review timed out." } };
  const packets = [
    { method: "item/reasoning/summaryPartAdded", params: { threadId: "s", turnId: "t", itemId: "i", summaryIndex: 0 } },
    { method: "item/reasoning/summaryTextDelta", params: { threadId: "s", turnId: "t", itemId: "i", summaryIndex: 0, delta: "\nActual text" } },
    { method: "item/completed", params: { threadId: "s", turnId: "t", item: { id: "i", type: "reasoning", summary: ["\nActual text"], content: [] } } },
    { method: "item/autoApprovalReview/started", params: reviewStart },
    { method: "item/autoApprovalReview/completed", params: reviewEnd },
  ];
  await writeFile(entry, `for (const packet of ${JSON.stringify(packets)}) process.stdout.write(JSON.stringify(packet)+'\\n');`);
  const child = spawn(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "native", entry], {
    env: { ...process.env, SDABLE_CODEX_PATH: process.execPath, SDABLE_ACP_ENDPOINT: `http://127.0.0.1:${address.port}`, SDABLE_ACP_TOKEN: "fixture" }, stdio: ["pipe", "pipe", "inherit"],
  });
  let output = ""; child.stdout.on("data", bytes => { output += bytes; });
  try {
    const [code] = await once(child, "exit"); expect(code).toBe(0);
    const forwarded = output.trim().split("\n").map(line => JSON.parse(line));
    expect(forwarded).toEqual([packets[1], { method: "item/reasoning/summaryTextDelta", params: { threadId: "s", turnId: "t", itemId: "i", summaryIndex: 0, delta: "" } }, ...packets.slice(2)]);
    expect(facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: "i" })[0]?.content.text).toBe("\nActual text");
    expect(facts.project("s", { sessionUpdate: "agent_thought_chunk", messageId: "i" })[0]?.sessionUpdate).toBe("sdable_item_status");
    const start = { sessionUpdate: "tool_call", toolCallId: "guardian_assessment:review-1", kind: "think",
      title: "Guardian Review", status: "in_progress", rawInput: { action } };
    const end = { sessionUpdate: "tool_call_update", toolCallId: start.toolCallId, status: "failed", rawInput: { action } };
    const unrelated = { ...start, toolCallId: "ordinary-tool" };
    expect(facts.project("other-session", start)).toEqual([start]);
    expect(facts.project("s", unrelated)).toEqual([unrelated]);
    expect(facts.project("s", start)[0]).toMatchObject({
      rawInput: reviewStart, _meta: { "sdable.com/native-facts": { turn: { id: "t" }, itemId: start.toolCallId } },
    });
    const settled = facts.project("s", end)[0];
    expect(settled).toMatchObject({ rawOutput: reviewEnd, status: "failed" });
    expect(settled?.rawInput).toBeUndefined();
    expect(facts.project("s", end)).toEqual([end]);
    expect(observed).toEqual(packets);
  } finally { child.kill(); const closing = server[Symbol.asyncDispose](); server.closeAllConnections(); await closing; await rm(directory, { recursive: true, force: true }); }
});

test.each(["Stop", "PostToolBatch"] as const)("managed Claude delivers native steering and its supplement at %s", async hookEvent => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-claude-steering-"));
  const entry = join(directory, "fake.mjs");
  const sdk = join(directory, "node_modules/@anthropic-ai/claude-agent-sdk");
  await mkdir(sdk, { recursive: true });
  await writeFile(join(sdk, "package.json"), JSON.stringify({ name: "@anthropic-ai/claude-agent-sdk", type: "module", main: "index.js" }));
  await writeFile(join(sdk, "index.js"), `export const HOOK_EVENTS = ["Stop", "PostToolBatch"];\nexport async function getSessionMessages() { return []; }\n`);
  await writeFile(join(directory, "resumed-session.js"), `export async function loadFullSessionHistory() { return []; }\n`);
  await writeFile(entry, `import {createInterface} from 'node:readline';
const send=message=>process.stdout.write(JSON.stringify(message)+'\\n');
let steered;
const boundary = new AbortController();
createInterface({input:process.stdin}).on('line', async line => {
 const r=JSON.parse(line);
 if(r.method==='initialize'){send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.106.0'},agentCapabilities:{},_meta:{steering:{supported:true}}}});return;}
 if(r.method==='session/new'){send({jsonrpc:'2.0',id:r.id,result:{sessionId:'s'}});return;}
 if(r.method==='_session/steering'){
  steered=r.params;
  if(${JSON.stringify(hookEvent)}==='PostToolBatch') boundary.abort();
  send({jsonrpc:'2.0',id:r.id,result:{outcome:'injected'}});return;
 }
 if(r.method==='session/prompt'){
  let hook={};
  for(let attempt=0;attempt<100;attempt++){
   const value=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/hook',{method:'POST',signal:boundary.signal,headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN,'content-type':'application/json'},body:JSON.stringify({session_id:'s',hook_event_name:${JSON.stringify(hookEvent)}})})
    .then(response=>response.json()).catch(error=>{
     if(error.name==='AbortError') return 'cancelled';
     throw error;
    });
   if(steered||attempt===99){hook=value;break;}
   await new Promise(resolve=>setTimeout(resolve,20));
  }
  const instructionResponse=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/turn-instructions',{method:'POST',headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN,'content-type':'application/json'},body:JSON.stringify({hook_event_name:'UserPromptSubmit',session_id:'s',prompt:'before\\nafter'})});
  const instructions=await instructionResponse.json();
  send({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn',steered,hook,instructions}});return;
 }
 send({jsonrpc:'2.0',id:r.id,result:{}});
});`);
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "claude", entry], process.env, () => {});
  const prompt = [{ type: "text", text: "before" }, { type: "image", data: "AA==", mimeType: "image/png" }, { type: "text", text: "after" }];
  try {
    expect((await peer.request("initialize", {}))._meta.steering).toMatchObject({ supported: true, contractVersion: 1, boundary: "claudeHooks" });
    await peer.request("session/new", { cwd: directory, mcpServers: [] });
    const answer = peer.request("session/prompt", { sessionId: "s", prompt: [{ type: "text", text: "user body" }] });
    const receipt = await peer.request("_session/steering", { sessionId: "s", prompt,
      _meta: { steering: { idleBehavior: "promptRequired" },
        "sdable.com/turn-supplement": { version: 1, instructions: "steer instruction", context: { marker: "steer" } } } });
    expect(receipt).toMatchObject({ outcome: "injected" });
    const [result] = await Promise.all([
      answer,
      peer.request("_session/steering/commit", { sessionId: "s", boundaryId: receipt.boundaryId, accepted: true }),
    ]);
    expect(result.steered.prompt).toEqual(prompt);
    expect(result.hook).toEqual(hookEvent === "PostToolBatch" ? "cancelled" : {});
    expect(result.instructions.hookSpecificOutput.additionalContext).toBe('steer instruction\n\n{"marker":"steer"}');
    expect(result.instructions.hookSpecificOutput.additionalContext).not.toContain("before");
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});

test("a steering supplement that was not admitted never reaches a later Turn", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-claude-steer-stale-"));
  const entry = join(directory, "fake.mjs");
  const sdk = join(directory, "node_modules/@anthropic-ai/claude-agent-sdk");
  await mkdir(sdk, { recursive: true });
  await writeFile(join(sdk, "package.json"), JSON.stringify({ name: "@anthropic-ai/claude-agent-sdk", type: "module", main: "index.js" }));
  await writeFile(join(sdk, "index.js"), `export const HOOK_EVENTS = ["Stop", "PostToolBatch"];\nexport async function getSessionMessages() { return []; }\n`);
  await writeFile(join(directory, "resumed-session.js"), `export async function loadFullSessionHistory() { return []; }\n`);
  await writeFile(entry, `import {createInterface} from 'node:readline';
const send=message=>process.stdout.write(JSON.stringify(message)+'\\n');
createInterface({input:process.stdin}).on('line', async line => {
 const r=JSON.parse(line);
 if(r.method==='initialize'){send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.106.0'},agentCapabilities:{},_meta:{steering:{supported:true}}}});return;}
 if(r.method==='session/new'){send({jsonrpc:'2.0',id:r.id,result:{sessionId:'s'}});return;}
 if(r.method==='session/prompt'){
  const response=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/turn-instructions',{method:'POST',headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN,'content-type':'application/json'},body:JSON.stringify({hook_event_name:'UserPromptSubmit',session_id:'s',prompt:'same body'})});
  send({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn',instructions:await response.json()}});return;
 }
 send({jsonrpc:'2.0',id:r.id,result:{}});
});`);
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "claude", entry], process.env, () => {});
  try {
    await peer.request("initialize", {});
    await peer.request("session/new", { cwd: directory, mcpServers: [] });
    const stale = await peer.request("_session/steering", { sessionId: "s", prompt: [{ type: "text", text: "same body" }],
      _meta: { steering: { idleBehavior: "promptRequired" }, "sdable.com/turn-supplement": { version: 1, instructions: "stale instruction" } } });
    expect(stale).toEqual({ outcome: "promptRequired", reason: "noRunningTurn", boundary: "claudeHooks" });
    const result = await peer.request("session/prompt", { sessionId: "s", prompt: [{ type: "text", text: "same body" }],
      _meta: { "sdable.com/turn-supplement": { version: 1, instructions: "new instruction" } } });
    expect(result.instructions.hookSpecificOutput.additionalContext).toBe("new instruction");
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});

test("a steering supplement is refused when the Session has no verified instruction channel", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-claude-steer-no-channel-"));
  const entry = join(directory, "fake.mjs");
  const sdk = join(directory, "node_modules/@anthropic-ai/claude-agent-sdk");
  await mkdir(sdk, { recursive: true });
  await writeFile(join(sdk, "package.json"), JSON.stringify({ name: "@anthropic-ai/claude-agent-sdk", type: "module", main: "index.js" }));
  await writeFile(join(sdk, "index.js"), `export const HOOK_EVENTS = ["Stop", "PostToolBatch"];\nexport async function getSessionMessages() { return []; }\n`);
  await writeFile(join(directory, "resumed-session.js"), `export async function loadFullSessionHistory() { return []; }\n`);
  await writeFile(entry, `import {createInterface} from 'node:readline';
const send=message=>process.stdout.write(JSON.stringify(message)+'\\n');
createInterface({input:process.stdin}).on('line', async line => {
 const r=JSON.parse(line);
 if(r.method==='initialize'){send({jsonrpc:'2.0',id:r.id,result:{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.106.0'},agentCapabilities:{},_meta:{steering:{supported:true}}}});return;}
 if(r.method==='session/resume'){send({jsonrpc:'2.0',id:r.id,result:{sessionId:'s'}});return;}
 if(r.method==='session/prompt'){await new Promise(resolve=>setTimeout(resolve,500));send({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn'}});return;}
 send({jsonrpc:'2.0',id:r.id,result:{}});
});`);
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "claude", entry], process.env, () => {});
  try {
    await peer.request("initialize", {});
    await peer.request("session/resume", { sessionId: "s", cwd: directory, mcpServers: [] });
    const prompt = peer.request("session/prompt", { sessionId: "s", prompt: [{ type: "text", text: "body" }] });
    const steer = await peer.request("_session/steering", { sessionId: "s", prompt: [{ type: "text", text: "steer" }],
      _meta: { steering: { idleBehavior: "promptRequired" }, "sdable.com/turn-supplement": { version: 1, instructions: "needs channel" } } });
    expect(steer).toEqual({ outcome: "promptRequired", reason: "unsupportedContent", boundary: "claudeHooks" });
    await prompt;
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});

test("managed Claude announces no Steering when the connector does not declare it", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-claude-undeclared-"));
  const entry = join(directory, "fake.mjs");
  const sdk = join(directory, "node_modules/@anthropic-ai/claude-agent-sdk");
  await mkdir(sdk, { recursive: true });
  await writeFile(join(sdk, "package.json"), JSON.stringify({ name: "@anthropic-ai/claude-agent-sdk", type: "module", main: "index.js" }));
  await writeFile(join(sdk, "index.js"), `export const HOOK_EVENTS = ["Stop", "PostToolBatch"];\nexport async function getSessionMessages() { return []; }\n`);
  await writeFile(join(directory, "resumed-session.js"), `export async function loadFullSessionHistory() { return []; }\n`);
  await writeFile(entry, `import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
 const r=JSON.parse(line);
 const result=r.method==='initialize'?{protocolVersion:1,agentInfo:{name:'@agentclientprotocol/claude-agent-acp',version:'0.106.0'},agentCapabilities:{}}:{};
 process.stdout.write(JSON.stringify({jsonrpc:'2.0',id:r.id,result})+'\\n');
});`);
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "claude", entry], process.env, () => {});
  try {
    expect((await peer.request("initialize", {}))._meta.steering.supported).toBe(false);
    await expect(peer.request("_session/steering", { sessionId: "s", prompt: [{ type: "image", data: "AA==", mimeType: "image/png" }] })).rejects.toThrow("capability is unavailable");
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});
test("managed Codex bridge fails the request on contradictory completion without publishing sibling suffixes", async () => {
  const directory = await mkdtemp(join(tmpdir(), "sdable-reasoning-conflict-"));
  const entry = join(directory, "fake.mjs");
  await writeFile(entry, `import {createInterface} from 'node:readline';
const emit=message=>process.stdout.write(JSON.stringify(message)+'\\n');
createInterface({input:process.stdin}).on('line', async line=>{
 const r=JSON.parse(line);
 for(const [method,params] of [['item/reasoning/summaryTextDelta',{itemId:'i',summaryIndex:0,delta:'Summary'}],['item/reasoning/textDelta',{itemId:'i',contentIndex:0,delta:'Raw'}],['item/completed',{item:{id:'i',type:'reasoning',summary:['Summary full'],content:['Rewritten']}}]]) {
  const response=await fetch(process.env.SDABLE_ACP_ENDPOINT+'/native',{method:'POST',headers:{authorization:'Bearer '+process.env.SDABLE_ACP_TOKEN},body:JSON.stringify({message:{method,params:{threadId:'s',turnId:'t',...params}}})});
  if(!response.ok)throw Error(await response.text());
  for(const carrier of (await response.json()).reasoning) emit({jsonrpc:'2.0',method:'session/update',params:{sessionId:'s',update:{sessionUpdate:'agent_thought_chunk',messageId:carrier.itemId,content:{type:'text',text:carrier.delta}}}});
 }
 emit({jsonrpc:'2.0',id:r.id,result:{stopReason:'end_turn'}});
});`);
  const output: any[] = [];
  const peer = new Peer(process.execPath, [fileURLToPath(new URL("./sdable-acp-bridge.ts", import.meta.url)), "codex", entry], process.env, message => output.push(message));
  let diagnostic = "";
  peer.child.stderr.on("data", bytes => { diagnostic += bytes; });
  try {
    await expect(peer.request("session/prompt", { sessionId: "s", prompt: [] })).rejects.toThrow("Upstream ACP exited (1)");
    expect(diagnostic).toContain("Native reasoning completion changed an observed section prefix");
    const updates = output.filter(p => p.params?.update.sessionUpdate === "agent_thought_chunk").map(p => p.params.update);
    expect(updates.map(p => p.content.text)).toEqual(["Summary", "Raw"]);
    expect(updates.map(p => p._meta.sdable.reasoning.kind)).toEqual(["summary", "raw"]);
    expect(output.some(p => p.params?.update.sessionUpdate === "sdable_item_status")).toBe(false);
  } finally {
    if (peer.child.exitCode === null && peer.child.signalCode === null) { const closed = once(peer.child, "exit"); peer.close(); await closed; }
    await rm(directory, { recursive: true, force: true });
  }
});
