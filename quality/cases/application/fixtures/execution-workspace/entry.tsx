import { requirementMarkdown } from "../../../../fixtures/data/requirement-markdown.ts";
import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import type { HistorySummary, HistorySource, HistoryTimelineNode, HistoryStepLine,HistoryPage,HistoryNodePage,HistoryNodesById,HistoryStepPage,HistoryMemberPage,HistoryEvent } from "@desktop/types/history";
import type { Requirement,ChangeStage } from "@desktop/types/change";
import type { ChangeRuntimeState, ChangeReadProjection } from "@desktop/types/projection";
import type { AttemptResourceMetrics } from "@desktop/types/runtime";
import type { EvidenceRecord,EvidenceBinding,EvidenceKind } from "@desktop/types/evidence";
import type { AppResponse } from "@desktop/types/errors";
import { ipcArguments,stringArgument,numberArgument } from "../../../../fixtures/tauri/browser-ipc.ts";
import { isRecord } from "../../../../contracts/value.ts";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime.ts";
import type { AgentInteractionRequest } from "@desktop/types/agentInteraction";
import { changeFixture,changeRuntimeFixture } from "../../../../fixtures/data/domain-data.ts";
type FixtureStep=Omit<HistoryStepLine,"anchorEventId"|"firstSequence"> & {eventIds:string[]};
type FixtureNode=HistoryTimelineNode & {eventIds?:string[];steps?:FixtureStep[];hasMore?:boolean};
declare const window:Window & {calls:{command:string;args:Record<string,unknown>}[];metricSamples:number;failEvidence:boolean;longEvidence:boolean;failReview:boolean;metricResponse:AttemptResourceMetrics|AppResponse|null|undefined;setWorkspacePath:(path:string)=>void;attend:()=>void};
import {useState} from "react";
    import {createRoot} from "react-dom/client";
    import {ChangeWorkspaceFixture} from "../../../changes/fixtures/ChangeWorkspaceFixture";
    import {EvidenceOriginalDialog} from "@desktop/features/projects/EvidenceOriginalDialog";
    import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
    import {mockIPC} from "@tauri-apps/api/mocks";
    import {ChangeStateMark} from "@desktop/features/projects/ChangeStateMark";
    import {locales} from "@desktop/i18n/locales";
    const t = locales["zh-CN"];
    window.calls = []; window.metricSamples = 0;
    mockIPC(async (command,payload) => {const args=ipcArguments(payload);
      window.calls.push({command,args});
      const route = new URLSearchParams(location.search);
      if (command === "get_work_round_projection") return { round: route.has("workRound") ? {
        roundId: "round", workerSessionId: "s", ordinal: 0,
      } : null, history: [] };
      if (command === "get_work_round_blockers") return route.has("workRound") ? humanBlockers.map((content, ordinal) => ({
        id: `blocker:${ordinal}`, changeId: "c", attemptId: "a", roundId: "round", originTurnId: "turn",
        content, revision: 0, decision: null, actionable: true, turnStartedAtMs: 1000,
      })) : [];
      if (command === "read_session_realtime_snapshot") {
        const records = structured ? humanBlockers : [{title:"待处理事项",explanation:"需要确认恢复路径",humanAction:"提供处理意见"}];
        const interactions: AgentInteractionRequest[] = route.has("attention") && !route.has("workRound") ? records.map((item, index) => ({
          requestId: `form:${index}`, projectId: "p", sessionId: "s", turnId: "turn", processed: false, revision: 0, presentation: "blocker",
          payload: {kind: "form", arguments: {message: `${item.title}\n\n${item.explanation}`, requestedSchema: {
            type: "object", properties: {reply: {type: "string", title: item.humanAction}}, required: ["reply"],
          }}},
        })) : [];
        return sessionRealtimeSnapshot({changeId: "c", interactions});
      }
      if (command === "get_evidence_original") { if (window.failEvidence) throw new Error("读取失败"); return args.evidenceId === "e4" ? "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='720' height='280'%3E%3Crect width='720' height='280' fill='%2323313c'/%3E%3Ctext x='32' y='72' fill='white' font-size='26'%3ERequirement evidence preview%3C/text%3E%3C/svg%3E" : args.evidenceId === "e2" ? "function verify() {\n  return true;\n}" : args.evidenceId === "e3" ? "$ pnpm test\n4 passed" : window.longEvidence ? "## 验证记录\n\n" + "### 核查步骤\n\n实际观察内容。\n\n".repeat(120) : "## 验证记录\n已验证主流程，离线场景尚未验证。"; }
      const summary=(eventId:string,sequence:number,kind:string,source:HistorySource,occurredAtMs:number|null=null):HistorySummary=>({eventId,sequence,kind,source,projectId:"p",changeId:"c",schemaVersion:1,occurredAtMs,recordedAtMs:300});
      const action={kind:"action",executionId:"start",revision:1};
      const timePolicy=new URLSearchParams(location.search).has("timePolicy");
      const history=timePolicy?[
        summary("instant:start",1,"actionStarted",{kind:"action",executionId:"instant",revision:1},1000),
        summary("instant:settled",2,"actionSettled",{kind:"action",executionId:"instant",revision:1},601000),
        summary("long:start",3,"actionStarted",{kind:"action",executionId:"long",revision:1},700000),
        summary("long:settled",4,"actionSettled",{kind:"action",executionId:"long",revision:1},701000),
        summary("unknown:start",5,"actionStarted",{kind:"action",executionId:"unknown",revision:1}),
        summary("unknown:settled",6,"actionSettled",{kind:"action",executionId:"unknown",revision:1}),
        summary("open:start",7,"actionStarted",{kind:"action",executionId:"open",revision:1},800000),
        summary("baseline",8,"importedBaseline",{kind:"import"},810000),
        summary("human",9,"humanDecisionRecorded",{kind:"change",revision:3},820000)
      ]:new URLSearchParams(location.search).has("authority")
        ? [summary("definition:old",1,"definitionConfirmed",{kind:"change",revision:1}),summary("review:current",2,"reviewSaved",{kind:"review",revision:2})]
        : new URLSearchParams(location.search).has("noTimes") ? []
        : [summary("action:start",1,"actionStarted",action),
          summary("step:workspacePreparation",2,"actionStepRecorded",action),summary("step:managedTools",3,"actionStepRecorded",action),summary("step:tiltStartup",4,"actionStepRecorded",action),summary("step:agentStartup",5,"actionStepRecorded",action),
          summary("attention:start",6,"humanAttentionRaised",{kind:"change",revision:2}),summary("decision:start",7,"humanDecisionRecorded",{kind:"change",revision:3})];
      const text=(zhCN:string,enUS:string)=>({zhCN,enUS});
      const node=(id:string,anchorEventId:string,sequence:number,title:string,overrides:Partial<FixtureNode>={}):FixtureNode=>({id,anchorEventId,firstSequence:sequence,orderSequence:sequence,orderSlot:1,memberCount:1,stepCount:0,summariesTruncated:false,display:"main",lane:"system",actor:null,timeKind:"instant",endRecorded:true,endAtMs:300,durationMs:null,result:"none",fragment:false,title:text(title,title),summaries:[],content:{kind:"event",eventKind:"changeCreated"},...overrides});
      const timeNodes=timePolicy?[
        node("action:instant","instant:settled",2,"接纳证明",{lane:"system",timeKind:"instant",endAtMs:601000,durationMs:null,result:"succeeded",eventIds:["instant:start","instant:settled"],content:{kind:"action",executionId:"instant",key:"admitEvidence",domain:"evidence",status:"completed",supersedesExecutionId:null}}),
        node("action:long","long:settled",4,"定义 Change",{lane:"system",timeKind:"longRunning",endAtMs:701000,durationMs:1000,result:"succeeded",eventIds:["long:start","long:settled"],content:{kind:"action",executionId:"long",key:"defineChange",domain:"change",status:"completed",supersedesExecutionId:null}}),
        node("action:unknown","unknown:settled",6,"验证 Candidate",{lane:"system",timeKind:"longRunning",endRecorded:true,endAtMs:null,durationMs:null,result:"failed",eventIds:["unknown:start","unknown:settled"],content:{kind:"action",executionId:"unknown",key:"verifyCandidate",domain:"change",status:"failed",supersedesExecutionId:null}}),
        node("action:open","open:start",7,"继续执行",{lane:"system",timeKind:"longRunning",endRecorded:false,endAtMs:null,durationMs:null,result:"unknown",fragment:true,content:{kind:"action",executionId:"open",key:"resumeChange",domain:"change",status:"active",supersedesExecutionId:null}}),
        node("event:baseline","baseline",8,"导入基线",{lane:"neutral",timeKind:"instant",endAtMs:810000,content:{kind:"event",eventKind:"importedBaseline"}}),
        node("event:human","human",9,"Human 决策",{lane:"human",actor:{kind:"human"},timeKind:"instant",endAtMs:820000,content:{kind:"event",eventKind:"humanDecisionRecorded"}})
      ]:null;
      const timeline=history.length===0?[]:timeNodes??(new URLSearchParams(location.search).has("authority")?[
        node("definition:old","definition:old",1,"确认 Definition",{lane:"human",actor:{kind:"human"},content:{kind:"event",eventKind:"definitionConfirmed"},summaries:[text("旧定义决定","Previous definition")]}),
        node("review:current","review:current",2,"保存 Review",{lane:"human",actor:{kind:"human"},content:{kind:"event",eventKind:"reviewSaved"},summaries:[text("当前验收意见","Current review")]})
      ]:[
        node("action:start","action:start",1,"确认后的启动过程",{timeKind:"longRunning",endRecorded:false,endAtMs:null,durationMs:null,result:"unknown",fragment:true,eventIds:["action:start","step:workspacePreparation","step:managedTools","step:tiltStartup","step:agentStartup"],steps:[
          {id:"step:workspacePreparation",key:"workspacePreparation",status:"completed",timeKind:"longRunning",endRecorded:true,endAtMs:120,durationMs:20,eventIds:["step:workspacePreparation"],fragment:false},
          {id:"step:managedTools",key:"managedTools",status:"completed",timeKind:"longRunning",endRecorded:true,endAtMs:130,durationMs:20,eventIds:["step:managedTools"],fragment:false},
          {id:"step:tiltStartup",key:"tiltStartup",status:"failed",timeKind:"longRunning",endRecorded:true,endAtMs:140,durationMs:30,eventIds:["step:tiltStartup"],fragment:false},
          {id:"step:agentStartup",key:"agentStartup",status:"pending",timeKind:"longRunning",endRecorded:false,endAtMs:null,durationMs:null,eventIds:["step:agentStartup"],fragment:true}
        ],content:{kind:"action",executionId:"start",key:"approveAndRun",domain:"change",status:"active",supersedesExecutionId:null}}),
        node("attention:start","attention:start",6,"Human 处理请求",{result:"needsInput",content:{kind:"event",eventKind:"humanAttentionRaised"},summaries:[text("Cursor 原生改名","Cursor native rename")]}),
        node("decision:start","decision:start",7,"Human 决策",{lane:"human",actor:{kind:"human"},content:{kind:"event",eventKind:"humanDecisionRecorded"},summaries:[text("先证明失败恢复，保留原验收边界","Prove failure recovery first")]})
      ]);
      const meta={projectId:"p",changeId:"c",historyVersion:1,completeFromSequence:1,hasEarlierGap:false,hasRawEvents:history.length>0,observedLastSequence:history.length,currentRevision:3,currentDefinitionRevision:2,currentCandidateBasis:"candidate:test"};
      if (command === "get_change_history") return {...meta,items:history,nextCursor:null,endCursor:history.length?{projectId:"p",changeId:"c",historyVersion:1,afterSequence:history.at(-1)!.sequence}:null} satisfies HistoryPage;
      if (command === "get_change_history_nodes") return {...meta,items:timeline.map(n=>{const{steps,eventIds,hasMore,...node}=n;return {...node,stepCount:steps?.length??0}}),nextCursor:null,endCursor:timeline.length?{projectId:"p",changeId:"c",historyVersion:1,orderSequence:timeline.at(-1)!.orderSequence,orderSlot:1,nodeId:timeline.at(-1)!.id}:null} satisfies HistoryNodePage;
      if (command === "get_change_history_nodes_by_id") return {...meta,items:timeline.filter(n=>(Array.isArray(args.nodeIds) && args.nodeIds.includes(n.id))).map(n=>{const{steps,eventIds,hasMore,...node}=n;return {...node,stepCount:steps?.length??0}})} satisfies HistoryNodesById;
      if (command === "get_change_history_steps") {if(!isRecord(args.query))throw Error("Missing history query");const nodeId=args.query.nodeId;return {...meta,items:(timeline.find(n=>n.id===nodeId)?.steps??[]).map((n,i)=>{const{eventIds,...step}=n;return{...step,anchorEventId:n.id,firstSequence:i+1}}),nextCursor:null,endCursor:null} satisfies HistoryStepPage;}
      if (command === "get_change_history_members") {if(!isRecord(args.query)||!isRecord(args.query.target))throw Error("Missing member target");const target=args.query.target;return {...meta,items:history.filter(item=>target.kind==="execution" || timeline.find(n=>n.id===target.nodeId)?.eventIds?.includes(item.eventId) || item.eventId===timeline.find(n=>n.id===target.nodeId)?.anchorEventId),nextCursor:null,endCursor:null} satisfies HistoryMemberPage;}
      if (command === "get_change_history_detail") {const eventId=stringArgument(args,"eventId");
        const item=history.find((entry)=>entry.eventId===eventId);
        if(!item)throw Error("Missing history fixture event: "+eventId);
        const data=eventId.startsWith("step:")?{kind:"actionStepRecorded",actionKey:"approveAndRun",key:eventId.slice(5),status:eventId==="step:tiltStartup"?"failed":"completed",startedAtMs:100,finishedAtMs:150}
          : eventId==="definition:old"?{kind:"definitionConfirmed",content:{description:"旧定义决定",frozen:{revision:1},requirements:[],documents:null,supersedesRevision:null}}
          : eventId==="review:current"?{kind:"reviewSaved",review:{revision:2,candidateBasis:"candidate:test",comments:{overall:"当前验收意见",requirements:{r1:"保留验证缺口"}}}}
          : eventId==="attention:start"?{kind:"humanAttentionRaised",executionId:"start",confirmationBasis:null,blockers:[{title:"Cursor 原生改名",explanation:"ACP 没有受支持的会话改名接口。",humanAction:"提供原生控制面和 sessionId 映射。"}]}
          : eventId==="decision:start"?{kind:"humanDecisionRecorded",executionId:"start",commandId:"cmd-1",originalBlockers:[],resolution:"先证明失败恢复，保留原验收边界",definitionRevision:1}
          : {kind:"actionStarted",key:"approveAndRun",actor:{kind:"human"},sessionId:null,attemptId:"a",supersedesExecutionId:null,steps:["workspacePreparation","managedTools","tiltStartup","agentStartup"]};
        return {...item,historyVersion:1,applicability:eventId==="decision:start"?"historical":eventId==="review:current"?"current":"notApplicable",data} satisfies HistoryEvent;
      }
      if (command === "get_change_review") return JSON.parse(localStorage.getItem("fixture-review") ?? '{"candidateBasis":"candidate:test","revision":7,"comments":{"overall":"","requirements":{}}}');
      if (command === "save_change_review") { if (window.failReview) throw new Error("保存失败"); const value={candidateBasis:args.candidateBasis,revision:7,draftVersion:numberArgument(args,"expectedDraftVersion")+1,comments:args.comments}; localStorage.setItem("fixture-review",JSON.stringify(value)); return value; }
      if (command === "get_attempt_resource_metrics") { if (window.metricResponse !== undefined) { if (window.metricResponse && "code" in window.metricResponse) throw window.metricResponse; return window.metricResponse; } if (new URLSearchParams(location.search).has("metricFailure")) throw new Error("采样不可用"); if (!new URLSearchParams(location.search).has("metrics")) return null; const sample=++window.metricSamples; return {sampledAtMs:Date.now(),cpuCores:sample===1?0.7:1.1,processRssBytes:(120+sample*8)*1048576,peakProcessRssBytes:(120+sample*8)*1048576,coverage:"ownedProcesses",generation:"fixture:first",diagnostics:[],processes:Array.from({length:12},(_,index)=>({pid:100+index,name:"worker-"+index,cpuCores:0.1,rssBytes:10485760}))}; }
      if (command === "inspect_attempt_workspace_usage") return {workspacePath:"/workspace/sdable/change-board",bytes:3221225472,files:175};
      return null;
    }, {shouldMockEvents:true});
    const originalReq:Requirement={changeId:"c",kind:"openSpec",spec:"board",operation:"added",contentFingerprint:"fixture",id:"r1",scenarios:[],content:"### 原生窗口访问边界\n进入 Board 必须启用原生全屏；返回 Projects 必须退出。\n例外：同次访问手动退出后不得强制重新全屏。"};
    const dedup=new URLSearchParams(location.search).has("dedup");
    const allKinds=new URLSearchParams(location.search).has("allKinds");
    const kinds:EvidenceKind[]=["text","code","terminal","image"];
    const evidence:EvidenceRecord[]=(allKinds?kinds.map((kind,i)=>({id:"e"+(i+1),attemptId:"a",kind,summary:["主流程验证记录","校验实现片段","自动化测试输出","运行结果截图"][i] ?? null})):dedup?[{id:"e1",attemptId:"a",kind:"text" as const,summary:"桌面观察"},{id:"e2",attemptId:"a",kind:"text" as const,summary:"窄窗口观察"},{id:"e3",attemptId:"old",kind:"text" as const,summary:"历史观察"}]:[]).filter(e=>e.attemptId==="a").map(e=>({...e,projectId:"p",changeId:"c",contentHash:"hash:"+e.id,source:"hostObservation" as const,observerSession:null,content:"resource reference"}));
    const bindings:EvidenceBinding[]=evidence.map((e,index)=>({id:"b"+index,evidenceId:e.id,requirementKey:"r1",source:"hostObservation",materialBasis:index===2&&dedup?"old":"current",applicabilityRationale:"观察对应要求",limitations:allKinds?[]:index<2?["离线场景尚未验证"]:["历史限制"]}));
    const mode=new URLSearchParams(location.search).get("requirement");
    const readingSamples: Record<string, Pick<Requirement, "content" | "scenarios">> = {
      markdown: requirementMarkdown,
      legacy: { content: "已有要求", scenarios: ["- **WHEN** 首次打开", "- **WHEN** 再次打开"] },
      long: { content: "要求".repeat(60), scenarios: [] },
      short: { content: "### 简短要求", scenarios: [] },
    };
    const req = { ...originalReq, ...readingSamples[mode ?? ""] };
    const requirements=new URLSearchParams(location.search).has("manyRequirements")
      ? [req,...Array.from({length:5},(_,index)=>({...req,id:"r"+(index+2),content:"### 独立验收单元 "+(index+2)}))]
      : new URLSearchParams(location.search).has("multipleRequirements") ? [req,{...req,id:"r2",content:"### 独立验收单元"}] : [req];
    if (requirements.length > 1 && evidence.length > 0) bindings.push({...bindings[0]!,id:"b:r2",requirementKey:"r2",limitations:["只适用于第二条要求"]});
    const requirementEvidence:ChangeReadProjection["requirementEvidence"]=requirements.map(requirement=>{
      const selected=bindings.filter(binding=>binding.requirementKey===requirement.id && binding.materialBasis==="current");
      return {requirementKey:requirement.id,evidenceIds:selected.map(binding=>binding.evidenceId),bindingIds:selected.map(binding=>binding.id),status:requirement.id==="r1"?"notApproved":requirement.id==="r2"?"approved":"unverified",reviewSummary:requirement.id==="r1"?"已有截图，尚未证明原生 API 调用边界。":null,reviewReason:requirement.id==="r1"?"完整 Scenario 核查：尚未观测原生 API 边界。":null,evidenceFeedback:dedup&&requirement.id==="r1"?[{bindingId:"b0",reason:"仅桌面截图的定点反馈"}]:requirement.id==="r2"&&selected.length?[{bindingId:"b:r2",reason:"仅第二条要求的定点反馈"}]:[]};
    });
    const bindingStates=bindings.map(binding=>({bindingId:binding.id,stale:binding.materialBasis==="old",missingRationale:false}));
    const structured=new URLSearchParams(location.search).has("structured");
    const humanBlockers=[{title:"Cursor 原生改名",explanation:"ACP 没有受支持的会话改名接口。",humanAction:"提供原生控制面和 sessionId 映射。"},{title:"辅助功能授权",explanation:"Native Preview 返回 tcc_accessibility unavailable。",humanAction:"在系统设置中允许 Native Preview 使用辅助功能。"}];
    function Harness(){
      const [original,setOriginal]=useState<EvidenceRecord|null>(null);
      const [reviewOpen,setReviewOpen]=useState(false);
      const noAttempt=new URLSearchParams(location.search).has("noAttempt");
      const stage: ChangeStage = new URLSearchParams(location.search).has("ready") ? "Ready" : noAttempt ? "Draft" : "Running";
      const [workspacePath, setWorkspacePath] = useState("/workspace/sdable/change-board");
      window.setWorkspacePath = setWorkspacePath;
      const [attention,setAttention]=useState(new URLSearchParams(location.search).has("attention")); window.attend=()=>setAttention(true);
      const state:ChangeRuntimeState=stage==="Ready"?{stage:"ready",acceptance:{kind:"awaitingHuman"}}:stage==="Draft"?{stage:"draft",activity:"editable"}:{stage:"running",activity:{kind:"idle"},attention:attention?{interactionIds:["interaction:fixture"]}:null,notices:attention?["attention"]:[]};
      const noTimes=new URLSearchParams(location.search).has("noTimes");
      const branchWorkspace=new URLSearchParams(location.search).has("branches")?{id:"workspace:runtime",state:"active" as const,baseRef:"sdable/runtime-branch",baseHead:"head",revision:1}:undefined;
      const change=changeFixture({id:"c",projectId:"p",createdAtMs:noTimes?null:10,stageEnteredAtMs:noTimes?null:20,stageEntryTimes:noTimes?{}:{Running:20},attemptId:noAttempt?null:"a",candidateBasis:noAttempt?null:"candidate:test",definitionRevision:new URLSearchParams(location.search).has("revision")?{revision:3,baseFrozenRevision:2,approved:false,proposal:null}:null,stage,frozenDefinition:noAttempt?null:{revision:2,destinationRef:"main",destinationHead:"head",semanticFingerprint:"fixture",specKeys:[],requirementKeys:[],principleKeys:[]},...(branchWorkspace?{workspace:branchWorkspace}:{}),requirements});
      return <><div className="samples">{([{stage:"draft",activity:"editable"},{stage:"running",activity:{kind:"executing"},attention:null,notices:[]},{stage:"running",activity:{kind:"idle"},attention:null,notices:[]},{stage:"ready",acceptance:{kind:"awaitingHuman"}},{stage:"done"},{stage:"cancelled"}] satisfies ChangeRuntimeState[]).map((s,i)=><span key={i}><ChangeStateMark state={s} label={s.stage} attentionLabel="待决策"/>{s.stage}</span>)}</div><button onClick={()=>setReviewOpen(true)}>返工</button><ChangeWorkspaceFixture reworkDialogOpen={reviewOpen} onCloseReworkDialog={()=>setReviewOpen(false)} onReworkReview={async()=>{}} change={change} runtime={changeRuntimeFixture({state,capabilities:{...changeRuntimeFixture({state}).capabilities}})} locale="zh-CN" t={t} services={[]} workspacePath={noAttempt?null:workspacePath} requirements={requirements} evidence={evidence} evidenceBindings={bindings} bindingStates={bindingStates} requirementEvidence={requirementEvidence} revealingWorkspace={false} evidenceKindLabel={x=>({text:"文本",code:"代码",terminal:"终端",image:"图片"}[x]??x)} onOpenWorkspace={()=>{}} onViewEvidence={setOriginal} />{original && <EvidenceOriginalDialog record={original} t={t} onClose={()=>setOriginal(null)}/>}</>;
    }
    createRoot(document.getElementById("root")!).render(<ErrorNotifications><Harness/></ErrorNotifications>);
