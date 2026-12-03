import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { AgentSession, SessionSubject } from "@desktop/types/session";
import type { EvidenceReviewNavigation, EvidenceReviewBySessionId } from "@desktop/features/projects/evidenceReviewPresentation";
import { agentSessionFixture, changeFixture, changeRuntimeFixture } from "../../../../fixtures/data/domain-data.ts";
import {useState} from "react";
import {ProjectSessionRail} from "@desktop/features/projects/ProjectSessionRail";
import {locales} from "@desktop/i18n/locales";
type Reviewer = {session:AgentSession;review:EvidenceReviewNavigation};
declare const window:Window & { addReviews:(items:Reviewer[])=>void;addDelegates:(count:number)=>void;updateReview:(id:string,status:EvidenceReviewNavigation["status"])=>void;review:(id:string,requester:string|null,order:number|null,status?:EvidenceReviewNavigation["status"])=>Reviewer;selection:()=>{selected:string|null;viewed:string|null} };
export function mountFixture(container: HTMLElement) {


const subject:SessionSubject={kind:"change",changeId:"change-1"};
const worker=(id:string,title:string):AgentSession=>agentSessionFixture({id,projectId:"project",sessionSpace:"changes",subject,status:"connected",title,adapter:"codex"});
const child=(id:string,order:number)=>({...worker(id,"Delegated "+order),parentSessionId:"worker-a",delegatedOrder:order,delegatedTask:"Delegated task "+order});
const reviewer=(id:string,requester:string|null,order:number|null,status:EvidenceReviewNavigation["status"]="working"):Reviewer=>({session:{...worker(id,"Untrusted source title"),trigger:"evidenceReview"},review:{requesterSessionId:requester,readyRequestId:null,order,status}});
const change = changeFixture({ id: "change-1", projectId: "project", title: "Change", stage: "Running" });
const runtime = changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } });
const page = { items: [{ ...runtime, change: { ...change, hasDescription: true } }], nextCursor: null, matchedCount: 1, totalCount: 1, version: "fixture" };
let currentSessions: AgentSession[] = [];
mockIPC(command => {
      if (command === "get_projection_invalidation_revision") return 1;
      if (command === "get_session_rail_changes") return { ...page, sessions: currentSessions.map(session => ({ session, eventCount: 1, unreadCount: 0, activeTurn: false, sessionViews: [] })) };
      if (command === "get_project_session_page") return { sessions: [], nextCursor: null };
      if (command === "read_session_realtime_snapshot") return { epoch: "fixture", sequence: 0, sessionId: null, changeId: null, queues: [], interactions: [], permissionAttention: [], connectionStates: {}, definition: { sessionRevision: 0, changeRevision: 0 }, activity: [] };
      throw Error("Unexpected " + command);
    }, { shouldMockEvents: true });
function App(){
      const [sessions,setSessions]=useState([worker("worker-a","Worker A"),worker("worker-b","Worker B"),child("delegate-1",1)]);
      currentSessions = sessions;
      const [reviews,setReviews]=useState<EvidenceReviewBySessionId>({});
      const [selected,setSelected]=useState<string|null>("worker-a");
      const [viewed,setViewed]=useState<string|null>(null);
      window.addReviews=items=>{setSessions(current=>[...current,...items.map(item=>item.session)]);setReviews(current=>({...current,...Object.fromEntries(items.map(item=>[item.session.id,item.review]))}));};
      window.addDelegates=count=>setSessions(current=>[...current,...Array.from({length:count},(_,i)=>child("delegate-extra-"+i,i+2))]);
      window.updateReview=(id,status)=>setReviews(current=>({...current,[id]:{...current[id]!,status}}));
      window.review=reviewer;
      window.selection=()=>({selected,viewed});
      const noop=()=>{};
      return <div className="board-shell" style={{display:"flex",width:320,height:520}}><ProjectSessionRail projectId="project" activeSpace="changes" behaviorSpace={null} sessions={sessions} evidenceReviewBySessionId={reviews} initializedSessions={sessions} behaviorSessions={[]} selectedChangeId={null} connectedSessionId={selected} viewedSubagentId={viewed} changeOrder={[]} sessionOrder={{}} collapsedChanges={{}} expandedChanges={{}} t={locales["en-US"]} intentReady={()=>true} agentConfigurationRequired={false} onConfigureAgent={noop} openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop} selectOverallSession={noop} selectProjectSession={noop} selectSubagent={session=>{setViewed(session.id);setSelected(session.parentSessionId ?? null);}} selectRailChange={noop} selectRailSession={(_change,id)=>{setSelected(id);setViewed(null);}} toggleCollapsed={noop} toggleExpanded={noop} startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop} enterSessionDrag={noop} dropChange={noop} dropSession={noop} endDrag={noop} startNewSessionPointer={noop} moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop}/></div>;
    }
return render(<App/>, { container });
}
