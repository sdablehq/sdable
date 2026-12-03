import { render } from "vitest-browser-react/pure";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {HistorySummary,HistorySource,HistoryTimelineNode,HistoryLocalizedText,HistoryStepLine,HistoryReadMetadata,HistoryReadPage,HistoryEvent,HistoryNodeCursor,HistoryStepCursor,HistoryMemberCursor,HistoryMemberTarget,HistoryCursor,HistoryNodesById,HistoryPage} from "@desktop/types/history";
import type {Locale} from "@desktop/i18n/locales";
import {ipcArguments,stringArgument,numberArgument} from "../../../../fixtures/tauri/browser-ipc";
import {isRecord} from "../../../../contracts/value";
import {changeFixture} from "../../../../fixtures/data/domain-data";
import {useState} from "react";
import {ExecutionDecisions} from "@desktop/features/projects/ExecutionDecisions";
interface Fixture {
  version: number; revision: number; actionSummary: boolean; draftDocuments: boolean;
  stepCount: number; memberCount: number; extra?: boolean;
  failMain?: boolean; failSteps?: boolean; failMembers?: boolean;
  bumpChangeRevision?: () => void; setLocale?: (locale: Locale) => void;
}
declare const window: Window & {fixture:Fixture};
export function mountFixture(container: HTMLElement, search: string) {


const summary=(id:string,sequence:number,kind:string,source:HistorySource={kind:"change",revision:sequence}):HistorySummary=>({eventId:id,projectId:"p",changeId:"c1",sequence,kind,schemaVersion:1,source,occurredAtMs:null,recordedAtMs:100});
const material=new URLSearchParams(search).has("material");
const definition=new URLSearchParams(search).has("definition");
const group=new URLSearchParams(search).has("group");
const events=Array.from({length:new URLSearchParams(search).has("growing")?100:new URLSearchParams(search).has("members")?322:new URLSearchParams(search).has("many")?65:35},(_,i)=>summary("e"+(i+1),i+1,i===0?"humanDecisionRecorded":i===1&&material?"evidenceRecorded":i===1&&definition?"definitionConfirmed":group&&i===29?"actionStarted":group&&(i===30||i===31)?"actionStepRecorded":group&&i===32?"actionSettled":i===30?"actionStarted":"draftUpdated",material&&i===1?{kind:"evidence",evidenceId:"evidence-1"}:group&&i>=29&&i<=32||!group&&i===30?{kind:"action",executionId:"action-1",revision:1}:{kind:"change",revision:i+1}));
const label=(zhCN:string,enUS:string):HistoryLocalizedText=>({zhCN,enUS});
const node=(id:string,anchorEventId:string,sequence:number,title:string,overrides:Partial<HistoryTimelineNode>={}):HistoryTimelineNode=>({id,anchorEventId,firstSequence:sequence,orderSequence:sequence,orderSlot:1,memberCount:1,stepCount:0,summariesTruncated:false,display:"main",lane:"neutral",actor:null,timeKind:"instant",endRecorded:true,endAtMs:100,durationMs:null,result:"none",fragment:false,title:label(title,title),summaries:[],content:{kind:"event",eventKind:"changeCreated"},...overrides});
const decisionNode=node("decision:e1","e1",1,"Human 决策",{lane:"human",actor:{kind:"human"},content:{kind:"event",eventKind:"humanDecisionRecorded"},summaries:[label("按原始决定处理","Original decision")]});
const actionFragment=node("action:action-1","e30",30,"确认后的启动过程",{lane:"system",timeKind:"longRunning",endRecorded:false,endAtMs:null,result:"unknown",fragment:true,memberCount:1,stepCount:1,content:{kind:"action",executionId:"action-1",key:"approveAndRun",domain:"change",status:"active",supersedesExecutionId:null}});
const actionSettled=node("action:action-1","e33",33,"确认后的启动过程",{lane:"system",timeKind:"longRunning",endRecorded:true,endAtMs:300,durationMs:200,result:"failed",memberCount:4,stepCount:1,firstSequence:30,orderSequence:30,content:{kind:"action",executionId:"action-1",key:"approveAndRun",domain:"change",status:"failed",supersedesExecutionId:null}});
const deletedNode=node("event:deleted","deleted",36,"删除 Change",{lane:"system",content:{kind:"event",eventKind:"changeDeleted"}});
const deleted=summary("deleted",36,"changeDeleted",{kind:"cleanup",requestKey:"cleanup-1"});
window.fixture = { version: 1, revision: 0,
      actionSummary: new URLSearchParams(search).has("action-summary"),
      draftDocuments: new URLSearchParams(search).has("draft-documents"),
      stepCount: 0, memberCount: 1 };
mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
      if(command==="get_projection_invalidation_revision") return window.fixture.revision;
      const changeId=stringArgument(args,"changeId");
      const query=isRecord(args.query)?args.query:{};
      const cursor=isRecord(query.cursor)?query.cursor:null;
      const target=isRecord(query.target)?query.target:{};
      const limit=typeof query.limit==="number"?query.limit:30;
      const cursorNumber=(key:string)=>cursor?numberArgument(cursor,key):0;
      const meta:HistoryReadMetadata={projectId:"p",changeId:changeId,historyVersion:window.fixture.version,completeFromSequence:1,hasEarlierGap:false,hasRawEvents:true,observedLastSequence:window.fixture.version===2?36:35,currentRevision:2,currentDefinitionRevision:2,currentCandidateBasis:null};
      const page=<T,C>(items:T[],cursorFor:(item:T)=>C,more=false,previousCursor:C|null=null):HistoryReadPage<T,C>=>({...meta,items,nextCursor:more?cursorFor(items.at(-1)!):null,endCursor:items.length?cursorFor(items.at(-1)!):previousCursor});
      let main=window.fixture.version===2?[deletedNode]:new URLSearchParams(search).has("no-main")?[]:group?[decisionNode,window.fixture.revision>0?actionSettled:actionFragment]:[decisionNode];
      if(new URLSearchParams(search).has("many")) main=Array.from({length:65},(_,i)=>node("many:"+i,"e"+(i+1),i+1,"里程碑 "+i,{summaries:i===0&&window.fixture.extra?[label("原始依据更新后的可读内容。".repeat(12),"Updated recorded content.")]:[]}));
      if(new URLSearchParams(search).has("members")) main=[{...actionFragment,stepCount:160,memberCount:322}];
      if(new URLSearchParams(search).has("growing")) main=[{...(window.fixture.revision>0?actionSettled:actionFragment),stepCount:window.fixture.stepCount,memberCount:window.fixture.memberCount}];
      if(command==="get_change_history_nodes"){
        const previousCursor:HistoryNodeCursor|null=cursor?{projectId:"p",changeId,historyVersion:numberArgument(cursor,"historyVersion"),orderSequence:numberArgument(cursor,"orderSequence"),orderSlot:numberArgument(cursor,"orderSlot"),nodeId:stringArgument(cursor,"nodeId")}:null;
        if(cursor && cursor.historyVersion!==window.fixture.version) throw {code:40120,data:{expected:cursor.historyVersion,actual:window.fixture.version},message:"History changed; reloading."};
        if(window.fixture.failMain && cursorNumber("orderSequence")===30){window.fixture.failMain=false;throw new Error("Main next page failed");}
        const matched=main.filter(n=>!cursor || n.orderSequence>cursorNumber("orderSequence") || n.orderSequence===cursorNumber("orderSequence") && n.orderSlot>cursorNumber("orderSlot"));
        const result=page(matched.slice(0,limit),n=>({projectId:"p",changeId:changeId,historyVersion:window.fixture.version,orderSequence:n.orderSequence,orderSlot:n.orderSlot,nodeId:n.id}),matched.length>limit,previousCursor);
        return result;
      }
      if(command==="get_change_history_nodes_by_id") {
        if(args.historyVersion!==window.fixture.version) throw {code:40120,message:"History changed; reloading."};
        const result:HistoryNodesById={...meta,items:main.filter(n=>(Array.isArray(args.nodeIds)?args.nodeIds:[]).includes(n.id))};
        return result;
      }
      if(command==="get_change_history_steps") {
        const previousCursor:HistoryStepCursor|null=cursor?{projectId:"p",changeId,historyVersion:numberArgument(cursor,"historyVersion"),nodeId:stringArgument(cursor,"nodeId"),firstSequence:numberArgument(cursor,"firstSequence"),stepId:stringArgument(cursor,"stepId")}:null;
        if(window.fixture.failSteps && cursor){window.fixture.failSteps=false;throw new Error("Step next page failed");}
        const all:HistoryStepLine[]=Array.from({length:new URLSearchParams(search).has("growing")?window.fixture.stepCount:new URLSearchParams(search).has("members")?160:1},(_,i)=>({id:"step:"+i,key:"prepare",status:window.fixture.revision>0?"failed":"active",timeKind:"longRunning",endRecorded:window.fixture.revision>0,endAtMs:window.fixture.revision>0?250:null,durationMs:window.fixture.revision>0?150:null,anchorEventId:"e"+(i*2+3),firstSequence:i*2+2,fragment:false}));
        const matched=all.filter(n=>n.firstSequence>(cursorNumber("firstSequence")));
        return page(matched.slice(0,limit),n=>({projectId:"p",changeId:changeId,historyVersion:window.fixture.version,nodeId:stringArgument(query,"nodeId"),firstSequence:n.firstSequence,stepId:n.id}),matched.length>limit,previousCursor);
      }
      if(command==="get_change_history_members") {
        const memberTarget:HistoryMemberTarget=target.kind==="execution"?{kind:"execution",executionId:stringArgument(target,"executionId")}:{kind:"node",nodeId:stringArgument(target,"nodeId")};
        const previousCursor:HistoryMemberCursor|null=cursor?{projectId:"p",changeId,historyVersion:numberArgument(cursor,"historyVersion"),target:memberTarget,afterSequence:numberArgument(cursor,"afterSequence")}:null;
        if(window.fixture.failMembers && cursor){window.fixture.failMembers=false;throw new Error("Member next page failed");}
        const all=new URLSearchParams(search).has("growing")?events.slice(0,window.fixture.memberCount):new URLSearchParams(search).has("members")?events:target.kind==="execution" || target.nodeId==="action:action-1"?events.slice(29,33):[events[0]!];
        const items=all.filter(n=>n.sequence>(cursorNumber("afterSequence")));
        return page(items.slice(0,limit),n=>({projectId:"p",changeId:changeId,historyVersion:window.fixture.version,target:memberTarget,afterSequence:n.sequence}),items.length>limit,previousCursor);
      }
      if(command==="get_change_history"){
        const previousCursor:HistoryCursor|null=cursor?{projectId:"p",changeId,historyVersion:numberArgument(cursor,"historyVersion"),afterSequence:numberArgument(cursor,"afterSequence")}:null;
        if(cursor && cursor.historyVersion!==window.fixture.version) throw {code:40120,data:{expected:cursor.historyVersion,actual:window.fixture.version},message:"History changed; reloading."};
        const all=window.fixture.version===2?[deleted]:new URLSearchParams(search).has("short")?events.slice(0,2):events;
        const after=cursorNumber("afterSequence");
        const matched=all.filter(item=>item.sequence>after).slice(0,limit);
        const last=matched.at(-1);
        const result:HistoryPage={projectId:"p",changeId:changeId,historyVersion:window.fixture.version,completeFromSequence:1,hasEarlierGap:false,items:matched.map(item=>({...item,changeId:changeId})),hasRawEvents:all.length>0,observedLastSequence:all.at(-1)?.sequence??0,endCursor:last?{projectId:"p",changeId:changeId,historyVersion:window.fixture.version,afterSequence:last.sequence}:previousCursor,nextCursor:all.some(item=>item.sequence>(last?.sequence??after))?{projectId:"p",changeId:changeId,historyVersion:window.fixture.version,afterSequence:last!.sequence}:null,currentRevision:2,currentDefinitionRevision:2,currentCandidateBasis:null};return result;
      }
      if(command==="get_change_history_detail"){
        if(args.historyVersion!==window.fixture.version) throw {code:40120,data:{expected:args.historyVersion,actual:window.fixture.version},message:"History changed; reloading."};
        const event=events.find(item=>item.eventId===args.eventId);if(!event)throw Error("Missing fixture event");
        const response:HistoryEvent={historyVersion:window.fixture.version,...event,schemaVersion:1,applicability:args.eventId==="e1"?("historical"):"notApplicable",data:args.eventId==="e1"?{kind:"humanDecisionRecorded",executionId:"action-1",commandId:"command-1",resolution:"按原始决定处理",originalBlockers:[],definitionRevision:1}:definition&&args.eventId==="e2"?{kind:"definitionConfirmed",content:{frozen:{revision:1},description:"# 历史原始说明",documents:{proposal:"## Old proposal",specs:[{capability:"old-capability",content:"### Requirement: old"}],design:"Old design",tasks:"Old tasks"},requirements:[],supersedesRevision:null}}:window.fixture.actionSummary&&args.eventId==="e33"?{kind:"actionSettled",receipt:{actionExecutionId:"action-1",projectId:"p",changeId:"c1",attemptId:null,sessionId:null,domain:"change",kind:"approveAndRun",status:"failed",failedStep:"prepare",errorCode:40007,recoverable:true,updatedAtMs:300,revision:1,technicalDetailDigest:"sha256:digest"}}:args.eventId==="e31"&&group?{kind:"actionStepRecorded",actionKey:"approveAndRun",key:"prepare",status:"active",startedAtMs:100,finishedAtMs:null}:((args.eventId==="e30"&&group)||args.eventId==="e31")?{kind:"actionStarted",key:"approveAndRun",actor:{kind:"human"},sessionId:null,attemptId:null,supersedesExecutionId:null,steps:["prepare"]}:material&&args.eventId==="e2"?{kind:"evidenceRecorded",record:{id:"evidence-1",projectId:"p",changeId:"c1",kind:"image",content:"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVQIHWP4z8DwHwAFgAI/ScLytQAAAABJRU5ErkJggg==",contentHash:"sha256:verified",summary:"新作者摘要"}}:window.fixture.draftDocuments&&args.eventId==="e2"?{kind:"draftUpdated",fields:[{field:"definitionDocuments",value:{proposal:"# Prior proposal",specs:[{capability:"prior-spec",content:"### Requirement: Prior"}],design:"Prior design",tasks:"Prior tasks"}},{field:"requirements",value:[{content:"**Prior requirement content**"}]}]}:{kind:"draftUpdated",fields:[{field:"description",value:args.eventId==="e2"?"":"精确旧正文"}]}};
        return response;
      }
      throw new Error("Unexpected command "+command);
    }, { shouldMockEvents: true });
function Harness() {
      const [revision, setRevision] = useState(1);
      const [locale, setLocale] = useState<Locale>("zh-CN");
      window.fixture.bumpChangeRevision = () => setRevision(value => value + 1);
      window.fixture.setLocale = setLocale;
      return <div className="stage-book__page-scroll" style={{ height: 440, overflow: "auto" }}>
        <ExecutionDecisions change={changeFixture({ id: "c1", projectId: "p", stage: "Running", revision, createdAtMs: 10, stageEntryTimes: { Running: 20 } })} locale={locale} active />
      </div>;
    }
return render(<Harness/>, { container });
}
