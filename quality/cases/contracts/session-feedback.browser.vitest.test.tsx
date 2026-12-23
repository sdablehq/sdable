import { render, renderHook } from "vitest-browser-react/pure";
import { inputMessageContent, predefinedMessageFields } from "../../../apps/desktop/src/lib/predefinedMessage.ts";
import { assert, expect } from "vitest";
import { beforeEach, test, vi } from "vitest";
import * as desktop from "../../../apps/desktop/src/lib/desktop.ts";
import { CreatedChangeCard } from "../../../apps/desktop/src/features/chat/CreatedChangeCard.tsx";
import { useProjectEntrySessionActions } from "../../../apps/desktop/src/features/projects/useProjectEntrySessionActions.tsx";
import { createProjectStore } from "../../../apps/desktop/src/state/project/projectStore.ts";
import { createElement } from "react";

vi.mock("../../../apps/desktop/src/lib/desktop.ts");
beforeEach(() => () => {
  vi.resetAllMocks();
});
import { isChangesNewSession, createdChangesForSession } from "../../../apps/desktop/src/features/projects/sessionFeedback.ts";
import type { AgentSession, SessionEvent, SessionMessagePart } from "../../../apps/desktop/src/types/session.ts";
import type { ChangeSummary } from "../../../apps/desktop/src/types/change.ts";

function required<T>(value: T | undefined): T {
  assert.ok(value !== undefined);
  return value;
}

const session = { id: "session", projectId: "project", sessionSpace: "changes", subject: null, status: "connected" } as AgentSession;
const receipt = { id: "created", projectId: "project", title: "真实标题", description: "创建介绍", stage: "Draft" };
function event(overrides: Partial<SessionMessagePart> = {}): SessionEvent {
  return { eventId: "event", sequence: 1, kind: "assistantMessage", content: "I created something", parts: [{ id: "tool", kind: "toolCall", status: "complete", toolName: "sdable_create_change", toolData: {name:"sdable_create_change",kind:"other"}, result: JSON.stringify(receipt), resultTruncated: false, arguments: null, argumentsTruncated: false, text: "", actionExecutionId: null, ...overrides }] };
}

test("created Change feedback only belongs to the Changes overall discussion", () => {
  assert.equal(isChangesNewSession(session), true);
  assert.equal(isChangesNewSession(null), false);
  for (const sessionSpace of ["settings", "specs", "principles", "guide"] as const) {
    assert.deepEqual(createdChangesForSession({ ...session, sessionSpace }, [event()], []), []);
  }
  assert.deepEqual(createdChangesForSession({ ...session, subject: { kind: "change", changeId: "existing" } }, [event()], []), []);
});

test("creation cards preserve real receipt identity across projection paging and deduplicate retries", () => {
  const result = createdChangesForSession(session, [event(), event({ toolName: "mcp.sdable.sdable_create_change" })], []);
  assert.deepEqual(result, [{ id: "created", projectId: "project", title: "真实标题", introduction: "创建介绍", anchor: null }]);
  const current = { id: "created", projectId: "project", title: "当前标题" } as ChangeSummary;
  assert.equal(required(createdChangesForSession(session, [event()], [current])[0]).title, "当前标题");
  assert.equal(createdChangesForSession({ ...session, status: "archived" }, [event()], []).length, 1);
});

test("observed Provider MCP envelopes use structuredContent and reject explicit error envelopes", () => {
  const envelope = {error:null,result:{_meta:null,content:[{type:"text",text:JSON.stringify(receipt)}],structuredContent:receipt}};
  assert.equal(required(createdChangesForSession(session, [event({toolName:"mcp.sdable.sdable_create_change",result:JSON.stringify(envelope)})], [])[0]).id, receipt.id);
  const textEnvelope = {error:null,result:{content:[{type:"text",text:JSON.stringify(receipt)}]}};
  assert.equal(createdChangesForSession(session, [event({result:JSON.stringify(textEnvelope)})], []).length, 1);
  for (const failed of [{...envelope,error:"transport failure"},{error:null,result:{...envelope.result,isError:true}},{error:null,result:{nested:receipt}}]) {
    assert.deepEqual(createdChangesForSession(session,[event({result:JSON.stringify(failed)})],[]),[]);
  }
  assert.deepEqual(createdChangesForSession(session, [event({toolName:"mcp.sdable.sdable_create_change",toolData:null})], []), []);
  assert.deepEqual(createdChangesForSession(session, [event({toolData:null})], []), []);
});

test("failure, text claims, another Project, other tools and subject sessions cannot create success cards", () => {
  for (const overrides of [{ status: "running" }, { status: "incomplete" }, { resultTruncated: true }, { result: "invalid" }, { result: JSON.stringify({ error: "failed" }) }, { kind: "text" }, { toolName: "sdable_materialize_change_definition", toolData:{name:"sdable_materialize_change_definition",kind:"other"} }, { result: JSON.stringify({ ...receipt, projectId: "foreign" }) }] as Partial<SessionMessagePart>[]) {
    assert.deepEqual(createdChangesForSession(session, [event(overrides)], []), []);
  }
  assert.deepEqual(createdChangesForSession({ ...session, subject: { kind: "change", changeId: "existing" } }, [event()], []), []);
});

test("creation card renders its authoritative introduction and opens exactly its Change", async () => {

    const result = required(createdChangesForSession(session, [event()], [])[0]); let opened = "";
    const { container } = await render(createElement(CreatedChangeCard, { result, locale: "zh-CN", onOpen: id => { opened = id; } }));
    assert.include(container.textContent, "真实标题");
    assert.include(container.textContent, "创建介绍");
    const button = Array.from(container.querySelectorAll("button")).find(button => button.textContent?.includes("打开 Change"));
    assert.ok(button); button.click(); assert.equal(opened, "created");

});

test("archive completion closes only its current Session and never resurrects a switched surface", async () => {
    for (const destination of ["same", "other-session", "detail"]) {
      const switched = destination !== "same";
      let release: () => void = () => assert.fail("archive release resolver was not installed"); const pending = new Promise(resolve => { release = () => resolve({ ...session, status: "archived", revision: session.revision + 1 }); });
      let surface: { kind: string; sessionId?: string } = { kind: "established", sessionId: "session" }; const views: string[] = [];
      vi.mocked(desktop.archiveAgentSession).mockImplementation(() => pending as never);
      const setSurface = Object.assign((value: { kind: string; sessionId?: string }) => { surface = value; }, { current: () => surface });
      const noop = () => {};
      const scope = { projectScope: createProjectStore("project"), workspaceView: "chat", selectedProject: { id: "project" }, selectedProjectIdRef: { current: "project" }, selectedChatSessionIdRef: { current: "session" }, t: { unknownError: "unknown" }, sessionHasActiveTurn: () => false, setArchivingSessionId: noop, setError: noop, setChatSurface: setSurface, setWorkspaceView: (view: string) => views.push(view), setChatEvents: noop, sessionEventCounts: {} };
      const actions = await renderHook(() => useProjectEntrySessionActions(scope as never));
      const archived = actions.result.current.archiveSelectedAgentSession({ ...session, sessionSpace: "settings" });
      if (destination === "other-session") surface = { kind: "established", sessionId: "other" };
      if (destination === "detail") { scope.workspaceView = "detail"; await actions.rerender(); }
      release(); assert.equal(await archived, !switched);
      assert.deepEqual(surface, destination === "other-session" ? { kind: "established", sessionId: "other" } : destination === "detail" ? { kind: "established", sessionId: "session" } : { kind: "closed" });
      assert.deepEqual(views, []);
    }

});

test("refine plan submits the draft trigger once and restores only a rejected request", async () => {
    for (const outcome of ["accepted", "rejected", "uncertain"]) {
      const calls: unknown[][] = []; const drafts: unknown[][] = []; const errors: string[] = [];
      let surface: {kind:string;sessionId?:string} = {kind:"closed"}; let release: () => void = () => assert.fail("refine release resolver was not installed");
      const pending = new Promise<void>(resolve => {release = resolve;});
      const noop = () => {};
      const setSurface = Object.assign((next: {kind:string;sessionId?:string}) => {surface = next;}, {current: () => surface});
      const scopeTarget: Record<PropertyKey, unknown> = {
        projectScope:createProjectStore("project"), selectedProject:{id:"project"}, selectedProjectIdRef:{current:"project"}, selectedChatSessionIdRef:{current:null}, activeDraftSessionIdRef:{current:null},
        workspaceView:"detail", locale:"en-US", t:{refinePlanMessageTitle:"Refine plan",refinePlanInitialMessage:"Refine this plan",unknownError:"unknown"}, getAgentPermissionMode:()=>"requestApproval",
        intentState:{projection:{triggerIntents:{refinePlan:"draft"},resolutions:{draft:{selection:{agent:"codex",model:"model",reasoningEffort:"high",serviceTier:null}}}}},
        agentModels:{codex:[{id:"model",isDefault:true,supportedReasoningEfforts:["high"]}]},
        agentMetadata:{definitions:[],entries:{codex:{needsRefresh:false,probe:{state:"ready",chatCapable:true}}},conversationAvailable:{codex:true},connectionLayers:[{adapter:"codex",install:{state:"ready",detail:null},connection:{state:"connected",detail:null},capability:{state:"ready",detail:null}}]},
        activeAdapterId:"other", pendingSessionRequest:null, setChatSurface:setSurface, sessionHasActiveTurn:()=>false,
        setChatStartError:(value:string)=>{if(value)errors.push(value);}, chatRailChangeOrder:[], setChatRailSessionOrder:noop,
      };
      const scope = new Proxy(scopeTarget, {get:(target,key)=>Reflect.has(target,key) ? Reflect.get(target,key) : noop});
      const implementation = {
        startAndSendAgentMessage:async(...args:unknown[])=>{calls.push(args);await pending;
          if(outcome==="rejected")throw {kind:"notAdmitted",reason:"applicationClosing"};
          if(outcome==="uncertain")throw Error("send failed");
          return {session:{id:"created",sessionSpace:"changes"},eventCount:1,transcript:{}};},
        listActionExecutions:async()=>[],
        listAgentSessions:async()=>{if(outcome==="uncertain")throw Error("lookup failed");return [];},
      };
      vi.mocked(desktop.startAndSendAgentMessage).mockImplementation(implementation.startAndSendAgentMessage as never);
      vi.mocked(desktop.listAgentSessions).mockImplementation(implementation.listAgentSessions as never);
      const { result } = await renderHook(() => useProjectEntrySessionActions(scope as never));
      const change = {id:"change",projectId:"project",contextChangeIds:["related"]};
      const first = result.current.refineChangePlan(change as never, (...args:unknown[])=>drafts.push(args));
      await vi.waitUntil(() => calls.length === 1);
      await result.current.refineChangePlan(change as never, (...args:unknown[])=>drafts.push(args));
      assert.equal(calls.length,1);
      const call = required(calls[0]);
      assert.equal(call.length, 1);
      expect(call[0]).toMatchObject({
        projectId: "project", sessionSpace: "changes", subject: { kind: "change", changeId: "change" },
        trigger: "refinePlan", adapter: null, model: null, reasoningEffort: null, serviceTier: null,
        content: "Refine this plan", messageSource: "sdable", messageTitle: "Refine plan",
        contextChangeIds: ["related"], images: [], imageOffsets: [], turnId: expect.stringMatching(/^turn:/),
      });
      release(); await first;
      assert.equal(drafts.length,outcome==="rejected"?1:0);
      if(outcome==="rejected") {assert.equal(required(drafts[0])[1],"Refine this plan");assert.equal(surface.kind,"draft");}
      if(outcome==="accepted") assert.equal(surface.sessionId,"created");
      assert.equal(errors.length,outcome==="accepted"?0:1);
    }

});


test("predefined edits load exact content and plain input never infers a title", () => {
  const fields = predefinedMessageFields({ title: "Refine plan", content: "Full original task" }, "user");
  const predefined = { eventId: "user", sequence: 1, kind: "userMessage", source: "sdable", ...fields } as SessionEvent;
  assert.equal(inputMessageContent(predefined), "Full original task");
  assert.equal(inputMessageContent({ ...predefined, source: "composer", content: "Human edit", parts: [] }), "Human edit");
  assert.equal(inputMessageContent({ ...predefined, parts: [] }), "Refine plan");
});
