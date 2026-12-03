import {mockIPC} from "@tauri-apps/api/mocks";
import {emit} from "@tauri-apps/api/event";
import {sessionRealtimeSnapshot} from "../../../../fixtures/data/session-realtime";
import {useState} from "react";
import {createRoot} from "react-dom/client";
import {AssistantThread} from "@desktop/features/chat/AssistantThread";
import {ChangeRuntimePanel} from "@desktop/features/projects/ChangeRuntimePanel";
import {locales} from "@desktop/i18n/locales";
import {predefinedMessageFields} from "@desktop/lib/predefinedMessage";
import type {SessionEvent} from "@desktop/types/session";
import type {AgentInteractionRequest} from "@desktop/types/agentInteraction";
import {changeFixture,agentModelFixture,agentTurnFixture} from "../../../../fixtures/data/domain-data";
import {ipcArguments} from "../../../../fixtures/tauri/browser-ipc";
import "@desktop/styles/app.scss";
import "@desktop/styles/button-surfaces.scss";
import "@desktop/features/projects/changeWorkspace.scss";

declare const window: Window & { requests: AgentInteractionRequest[]; responses: Record<string,unknown>[]; fail: boolean; continuationFail: boolean; reads: number; readFail: boolean; commands: string[]; publishInteractions(): Promise<void>; };
const base = {projectId:"p", sessionId:"s", turnId:"t", processed:false, revision:1, presentation:"blocker" as const};
const question = {id:"q1",header:"Choice",question:"Choose a route",options:[{label:"First",description:"First route"},{label:"Second",description:"Second route"}]};
const params=new URLSearchParams(location.search), kind=params.get("kind") ?? "questions";
const locale=params.has("zh") ? "zh-CN" : "en-US";
const payload: AgentInteractionRequest["payload"] = kind === "questions" ? {kind,arguments:{questions:[question]}}
 : kind === "form" ? {kind,arguments:{message:"Enter deployment details",requestedSchema:{type:"object",properties:{name:{type:"string",title:"Name",minLength:3}},required:["name"]}}}
 : kind === "url" ? {kind,arguments:{message:"Complete external check",url:"https://example.com/verify"}}
 : kind === "definitionRevision" ? {kind,arguments:{proposalRevision:2,proposalFingerprint:"exact",submissionFingerprint:"submission"}}
 : kind === "permission" ? {kind,arguments:{toolCall:{toolCallId:"native",title:"Native permission"},options:[{optionId:"allow-once",name:"Allow once",kind:"allow_once"},{optionId:"deny",name:"Deny",kind:"reject_once"}]}}
 : {kind:"questions",arguments:{questions:[question]}};

window.requests=[{...base,requestId:"one",presentation:params.has("modal") || kind==="permission" ? "modal" : "blocker",...(kind==="permission"?{projectId:null}:{}),payload,...(kind==="definitionRevision"?{definitionProposal:params.has("stale")?{changeId:"c",actionable:false,unavailableReason:"This proposal is no longer current."}:{changeId:"c",description:"Update the delivery scope.",actionable:true,unavailableReason:null,documents:{proposal:"## Why\nRead the **exact proposal**.\n\n## What Changes\nPreserve the delivery boundary.",design:"## Design\nPreserve authority.",tasks:"- [ ] Review the proposal",specs:[{capability:"delivery",content:"### Requirement: Exact basis\nThe system SHALL preserve the basis.\n\n#### Scenario: Confirm\n- WHEN Human confirms\n- THEN apply exactly."}]}}}:{})}];
if(kind==="definitionRevision" && params.has("titleOnly") && !params.has("stale")) window.requests[0]!.definitionProposal={changeId:"c",title:"Reviewed title",actionable:true,unavailableReason:null,review:{previousTitle:"Recorded original title",impact:{titleChanged:true,descriptionChanged:false,documentsChanged:false,definitionChanged:false}}};
if(kind==="definitionRevision" && window.requests[0]!.definitionProposal){
 const proposal=window.requests[0]!.definitionProposal;
 if(params.has("historical")){proposal.actionable=false;proposal.unavailableReason="This exact proposal has been superseded.";}
}
if(params.has("multiple"))window.requests.push({...window.requests[0]!,requestId:"two",turnId:"missing"});
if(params.has("unknown"))window.requests[0]!.sessionId="";
const continuationEvents: SessionEvent[] = params.has("continued") ? [{
 eventId:"user:interaction-continue:one",sequence:3,kind:"userMessage",source:"sdable",
 ...predefinedMessageFields({title:locale==="zh-CN"?"处理交互并继续":"Continue after interaction",content:"Read the persisted Human answer and continue the conversation."},"user:interaction-continue:one"),
}] : [];
if(params.has("continued")){
 window.requests[0]!.processed=true;
 window.requests[0]!.historyText=JSON.stringify({content:"Approved reference"});
 window.requests[0]!.result={kind:"answered"};
 window.requests[0]!.continuation={commandId:"interaction-continue:one",turnId:"interaction-continue:one",error:null};
}
window.commands=[];window.responses=[];window.reads=0;window.readFail=false;window.fail=false;window.continuationFail=false;
const realtimeSequence: Record<string, number> = {};
window.publishInteractions = async () => {
 for (const projectId of ["", "p"]) {
  for (const request of window.requests) {
   const sequence = (realtimeSequence[projectId] ?? 0) + 1;
   realtimeSequence[projectId] = sequence;
   await emit("sdable-session-realtime", {epoch:"fixture",sequence,kind:"interaction",projectId,sessionId:"s",changeId:null,
    entityId:request.requestId,payload:structuredClone(request)});
  }
 }
};
mockIPC(async(command,payload)=>{
 const args=ipcArguments(payload);window.commands.push(command);
 if(command==="get_projection_invalidation_revision")return 1;
 if(command==="get_agent_permission_attention")return [];
 if(command==="read_session_realtime_snapshot"){window.reads++;if(window.readFail)throw Error("Interaction read failed");return sessionRealtimeSnapshot({ epoch: "fixture",sessionId:args.changeId ? null : "s",changeId:typeof args.changeId === "string" ? args.changeId : null,interactions:structuredClone(window.requests),sequence:realtimeSequence[String(args.projectId ?? "")] ?? 0});}
 if(command==="get_agent_interaction"||command==="get_change_interactions"){window.reads++;if(window.readFail)throw Error("Interaction read failed");return structuredClone(window.requests);}
 if(command==="list_session_messages")return {sessionId:"s",paused:false,pauseReason:null,error:null,messages:[]};
 if(command==="get_session_steering")return {supported:false,available:false};
 if(command==="decide_definition_revision"){
  window.responses.push(args);if(window.fail)throw Error("Answer was not saved");
  const item=window.requests.find(item=>item.requestId==="one")!;
  item.processed=true;item.revision++;item.continuation=null;
  if(item.definitionProposal)item.definitionProposal={...item.definitionProposal,actionable:false};
  await window.publishInteractions();
  return changeFixture({id:"c",projectId:"p",stage:"Running"});
 }
 if(command==="process_session_interaction"){
  window.responses.push(args);if(window.fail)throw Error("Answer was not saved");
  const item=window.requests.find(item=>item.requestId===args.requestId)!;
  item.processed=true;
  item.revision++;
  if(args.response){item.historyText=JSON.stringify(args.response);item.result={kind:"answered"};}
  item.continuation=args.continueSession?{commandId:"continue:"+item.requestId,turnId:null,error:window.continuationFail?"Provider unavailable":null}:null;
  await window.publishInteractions();
  return {processed:true,sourceSessionId:item.sessionId,event:null,continuation:item.continuation};
 }
 if(command==="respond_agent_interaction"){window.responses.push(args);window.requests=[];return {eventId:"answer",sequence:3,kind:"systemNotice",content:"recorded",parts:[]};}
 return null;
},{shouldMockEvents:true});
const labels={emptyLabel:"Empty",inputPlaceholder:"Message",sendLabel:"Send",runningLabel:"Running",thinkingLabel:"Thinking",planLabel:"Plan",toolRunningLabel:"Tool",toolCompleteLabel:"Done",toolStoppedLabel:"Stopped",stopLabel:"Stop",editLabel:"Edit",editCancelLabel:"Cancel",agentLabel:"Agent",modelLabel:"Model",reasoningEffortLabel:"Reasoning",speedLabel:"Speed",standardSpeedLabel:"Standard",fastSpeedLabel:"Fast",permissionModeLabel:"Permission",requestApprovalLabel:"Ask",approveForMeLabel:"Approve",fullAccessLabel:"Full",attachmentLabel:"Attach",removeAttachmentLabel:"Remove",copyLabel:"Copy",commandLabel:"Command"};
const noop=()=>{};
function Harness(){
 const [runtime,setRuntime]=useState(params.has("runtime"));
 const pending = window.requests[0];
 const definitionRevision = pending?.payload.kind === "definitionRevision" && !pending.processed && pending.definitionProposal
  ? { revision: pending.payload.arguments.proposalRevision, baseFrozenRevision: 1, approved: false, proposal: pending.definitionProposal }
  : null;
 return <main style={{maxWidth:1100,margin:"24px auto",padding:20}}><nav><button onClick={()=>setRuntime(!runtime)}>Switch surface</button><button onClick={()=>{window.requests=window.requests.map(item=>({...item,presentation:"blocker",revision:item.revision+1}));void window.publishInteractions();}}>End origin</button></nav>
 <div hidden={runtime} data-surface="chat"><AssistantThread {...labels} projectId="p" sessionId="s" composerIdentity="s" locale={locale} events={[{eventId:"a",kind:"assistantMessage",content:"Review the outstanding request below.",sequence:1,parts:[]},...(params.has("multiMessages")?[{eventId:"other",kind:"assistantMessage" as const,content:"A later message.",sequence:2,parts:[]}]:[]),...continuationEvents]} turns={[agentTurnFixture({id:"t",sessionId:"s",eventId:params.has("missingAnchor") ? "not-loaded" : "a",status:"completed",phase:"terminal",startedAtMs:1})]} composerKey="fixture-input" agents={[]} agent="test" onAgentChange={noop} permissionMode="approveForMe" onPermissionModeChange={noop} models={[agentModelFixture({id:"test",name:"Test",inputModalities:["text"]})]} model="test" modelSelectionEnabled onSend={async()=>({kind:"accepted"})}/></div>
 <div hidden={!runtime} className="change-detail-panels" data-surface="runtime"><div className="stage-book__page-scroll" hidden={!runtime}><ChangeRuntimePanel change={changeFixture({id:"c",projectId:"p",stage:"Running",definitionRevision})} services={[]} workspacePath={null} revealingWorkspace={false} onOpenWorkspace={noop} locale={locale} t={locales[locale]}/></div></div>
 </main>;
}
createRoot(document.getElementById("root")!).render(<Harness/>);
