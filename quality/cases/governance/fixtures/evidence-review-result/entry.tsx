import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc.ts";
import type { EvidenceReviewDetail, EvidenceReviewPage, ReviewPreviewContext } from "@desktop/types/evidenceReview";
import type { Requirement, Change } from "@desktop/types/change";
import type { SessionEvent, AgentHistoryState } from "@desktop/types/session";
import type { EvidenceReviewReference } from "@desktop/features/evidence/useEvidenceReview";
import type { Dispatch, SetStateAction } from "react";
import { changeFixture, agentModelFixture } from "../../../../fixtures/data/domain-data.ts";
import {useState} from "react";
import {EvidenceReviewScope} from "@desktop/features/evidence/EvidenceReviewScope";
import {ReviewerReviewPopover} from "@desktop/features/evidence/ReviewerReviewPopover";
import {ChangeCodeReviewSummary} from "@desktop/features/evidence/ChangeCodeReviewSummary";
import {EvidenceReviewPopover} from "@desktop/features/evidence/EvidenceReviewPopover";
import {ChangeVerification} from "@desktop/features/projects/ChangeVerification";
import {AssistantThread} from "@desktop/features/chat/AssistantThread";
import {AgentHistoryStatus} from "@desktop/features/chat/AgentHistoryStatus";
import {locales} from "@desktop/i18n/locales";
import "@desktop/styles/app.scss";
type Pending = {args:Record<string,unknown>;resolve:(value:unknown)=>void;reject:(reason:unknown)=>void};
declare const window: Window & { makeReview:(extra?:Partial<EvidenceReviewDetail>)=>EvidenceReviewDetail; reviews:Record<string,EvidenceReviewDetail>; directory:EvidenceReviewPage;nextPage:EvidenceReviewPage;calls:{command:string;args?:InvokeArgs|undefined}[];pending:Pending[];pendingLists:Pending[];holdReads:boolean;holdLists:boolean;failRead:boolean;failList:boolean;setChange:Dispatch<SetStateAction<Change>>;showRequirements:Dispatch<SetStateAction<boolean>>;mode:Dispatch<SetStateAction<string>>;refresh:()=>void;selectReviewer:Dispatch<SetStateAction<string>>;showReview:Dispatch<SetStateAction<EvidenceReviewReference|null>>;selectScope:Dispatch<SetStateAction<{projectId:string;changeId:string}>>;setMessages:Dispatch<SetStateAction<SessionEvent[]>> };
export function mountFixture(container: HTMLElement) {


const requirement:Requirement={id:"req",changeId:"change",kind:"openSpec",spec:"proof",operation:"added",content:"The frozen promise",scenarios:["The observed scenario"],contentFingerprint:"frozen"};
const secondRequirement={...requirement,id:"req-2",content:"The second frozen promise"};
const previewService=(serviceId:string,name:string,availability:ReviewPreviewContext["availability"]):ReviewPreviewContext["services"][number]=>({serviceId,name,availability,presentation:"embeddedBrowser",state:"running",error:null,diagnostic:null});
window.makeReview = (extra:Partial<EvidenceReviewDetail>={}) => ({projectId:"project",changeId:"change",reviewSessionId:"review",executionId:"ready-request",createdAtMs:123,status:"changesRequested",codebase:null,historicalBindingVerdicts:null,applicability:{state:"current",reason:null},requirementKeys:["req"],approvedCount:0,requirementCount:1,policyDigest:"policy",materialBasis:"basis",requirements:[requirement],evidence:[{id:"evidence",projectId:"project",changeId:"change",attemptId:"attempt",observerSession:"worker",source:"agentReport",kind:"text",contentHash:"hash",summary:"Recorded observation",content:"# Persisted evidence\nExact observation."}],bindings:[{id:"binding",evidenceId:"evidence",requirementKey:"req",applicabilityRationale:"Supports the frozen scenario",limitations:["Recovery was not observed"],source:"agentReport",materialBasis:"basis"}],verdicts:[{requirementKey:"req",approved:false,reason:"Record the actual recovery before claiming this promise.",summary:null,evidenceFeedback:[]}],previewContext:{projectServices:null,selection:null,availability:"available",reason:"Only the first Preview service is available",diagnostic:null,services:[previewService("available","Available service","available"),previewService("unavailable","Unavailable service","unavailable"),previewService("unknown","Unobserved service","unknown")]},failure:null,failureDiagnostic:null,continuation:{canContinue:false,reason:"This fixture has a completed or historical review",active:false,stopRequested:false,recoveryAvailable:false},...extra});
const makeReviewBeforeA=window.makeReview;
window.makeReview=(extra:Partial<EvidenceReviewDetail>={})=>{const record=makeReviewBeforeA(extra);const status=record.status;return {...record,status,codebase:extra.codebase!==undefined?extra.codebase:status==="approved"?{approved:true,summary:"Saved code summary: recovery verified.",reason:"Code is sound on the saved basis."}:status==="changesRequested"?{approved:false,summary:"Saved code summary: recovery still missing.",reason:"Code needs a recovery path."}:null,verdicts:record.verdicts?.map(item=>({...item,summary:item.summary??null,evidenceFeedback:[{bindingId:"binding",reason:"This evidence does not demonstrate recovery."}]}))??null,historicalBindingVerdicts:extra.historicalBindingVerdicts??null,previewContext:record.previewContext?{...record.previewContext,projectServices:[{serviceId:"available",name:"Configured service",presentation:"embeddedBrowser"}],selection:{source:"frozen",selectedServiceIds:["available"],effectiveServices:[{serviceId:"available",name:"Configured service",presentation:"embeddedBrowser"}],basisDigest:"digest"}}:null};};
window.reviews={review:window.makeReview(),ancient:window.makeReview({reviewSessionId:"ancient",status:"approved",approvedCount:1,applicability:{state:"historical",reason:"The selected material changed"},verdicts:[{requirementKey:"req",approved:true,reason:"The historical observation was sufficient.",summary:null,evidenceFeedback:[]}],previewContext:null}),legacy:window.makeReview({reviewSessionId:"legacy",status:"incomplete",verdicts:null,historicalBindingVerdicts:[{bindingId:"binding",approved:false,reason:"Older material was insufficient."}],applicability:{state:"historical",reason:"Legacy material"},previewContext:null})};
window.directory={revision:1,reviews:[window.reviews.review!],nextCursor:null,codeReview:window.reviews.review!,reviewInProgress:false};
window.nextPage={revision:1,reviews:[window.reviews.ancient!],nextCursor:null,codeReview:window.reviews.review!,reviewInProgress:false};
window.calls=[];
window.pending=[];
window.pendingLists=[];
window.holdReads=false;
window.holdLists=false;
window.failRead=false;
mockIPC((command,payload)=>{
      const args=ipcArguments(payload);
      window.calls.push({command,args});
      if(command==="list_evidence_reviews" && window.failList)return Promise.reject("Review directory unavailable");
      if(command==="list_evidence_reviews")return window.holdLists?new Promise<unknown>((resolve,reject)=>window.pendingLists.push({args,resolve,reject})):Promise.resolve(args.cursor?window.nextPage:window.directory);
      if(command==="get_evidence_review") {
        if(window.holdReads)return new Promise((resolve,reject)=>window.pending.push({args,resolve,reject}));
        if(window.failRead)return Promise.reject("Review store unavailable");
        return Promise.resolve(window.reviews[stringArgument(args,"reviewSessionId")]);
      }
      throw Error("Unexpected command: "+command);
    }, { shouldMockEvents: true });
const labels={"emptyLabel":"emptyLabel","inputPlaceholder":"inputPlaceholder","sendLabel":"sendLabel","thinkingLabel":"thinkingLabel","planLabel":"planLabel","toolRunningLabel":"toolRunningLabel","toolCompleteLabel":"toolCompleteLabel","stopLabel":"stopLabel","editLabel":"editLabel","editCancelLabel":"editCancelLabel","agentLabel":"agentLabel","reasoningEffortLabel":"reasoningEffortLabel","speedLabel":"speedLabel","standardSpeedLabel":"standardSpeedLabel","fastSpeedLabel":"fastSpeedLabel","permissionModeLabel":"permissionModeLabel","requestApprovalLabel":"requestApprovalLabel","approveForMeLabel":"approveForMeLabel","fullAccessLabel":"fullAccessLabel","attachmentLabel":"attachmentLabel","removeAttachmentLabel":"removeAttachmentLabel","copyLabel":"copyLabel"};
const history:AgentHistoryState={kind:"unavailable",reason:"Provider history unavailable",retryable:false};
function Harness(){
      const [mode,setMode]=useState("worker"); const [revision,setRevision]=useState(1); const [reviewer,setReviewer]=useState("review"); const [direct,setDirect]=useState<EvidenceReviewReference|null>(null);
      const [change,setChange]=useState(changeFixture({id:"change",projectId:"project",stage:"Running",attemptId:"attempt"})); const [showRequirements,setShowRequirements]=useState(true);
      window.setChange=setChange; window.showRequirements=setShowRequirements;
      const [scope,setScope]=useState({projectId:"project",changeId:"change"}); const [messages,setMessages]=useState<SessionEvent[]>([]); const [requested,setRequested]=useState<{requirementKey:string}|null>(null);
      window.mode=setMode; window.refresh=()=>setRevision(value=>value+1); window.selectReviewer=setReviewer; window.showReview=setDirect; window.selectScope=setScope; window.setMessages=setMessages;
      return <EvidenceReviewScope {...scope} revision={revision} locale="en-US" canNavigateRequirement={(changeId,key)=>changeId==="change"&&["req","req-2"].includes(key)} onNavigateRequirement={(_changeId,key)=>{setRequested({requirementKey:key});setMode("requirement");}}>
        <section id="worker" hidden={mode!=="worker"} style={{height:640}}><AssistantThread {...labels} events={messages} locale="en-US" composerIdentity="worker" composerKey="fixture-input"
          agents={[]} agent="codex" onAgentChange={()=>{}} models={[agentModelFixture({id:"model",name:"Model",inputModalities:["text","image"]})]} model="model" modelSelectionEnabled permissionModes={["approveForMe"]} permissionMode="approveForMe" onPermissionModeChange={()=>{}}
          onSend={async()=>{window.calls.push({command:"send"});return {kind:"accepted"};}}
          historyContent={()=> <AgentHistoryStatus history={history} governanceEvents={[]} locale="en-US" onRetry={()=>{}} />} hideEmptyHistory
          /></section>
        <section id="reviewer" hidden={mode!=="reviewer"}>{mode==="reviewer" && <ReviewerReviewPopover reviewSessionId={reviewer} revision={revision} locale="en-US"/>}</section>
        <section id="requirement" hidden={mode!=="requirement"} className="stage-book__page-scroll" style={{height:640,overflow:"auto"}}><ChangeCodeReviewSummary change={change}/><ChangeVerification locale="en-US" t={locales["en-US"]} change={changeFixture({id:"change",projectId:"project",stage:"Running",attemptId:"attempt"})} requestedRequirement={requested}
          requirements={showRequirements?[requirement,secondRequirement]:[]} evidence={[]} evidenceBindings={[]} requirementEvidence={[]} bindingStates={[]} evidenceKindLabel={kind=>kind} onViewEvidence={()=>{throw Error("Unexpected evidence action");}}/><div style={{height:600}}/></section>
        {direct && <EvidenceReviewPopover reference={direct} revision={revision} locale="en-US" label="Open selected review" title="Selected review"/>}
      </EvidenceReviewScope>;
    }
return render(<Harness/>, { container });
}
