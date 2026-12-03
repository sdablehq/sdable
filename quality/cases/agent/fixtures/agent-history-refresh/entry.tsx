import { planRecord } from "../../../../../apps/desktop/src/features/chat/definitionPlanTestFixtures.ts";
import { render } from "vitest-browser-react/pure";
import { useProjectScope } from "@desktop/state/project/useProjectStore";
import {AssistantThread} from "@desktop/features/chat/AssistantThread";
import {assistantThreadFixtureProps} from "../../../../fixtures/data/assistant-thread";
import type {AgentInteractionRequest} from "@desktop/types/agentInteraction";
import {mockIPC} from "@tauri-apps/api/mocks";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import {ipcArguments} from "../../../../fixtures/tauri/browser-ipc";
import {agentSessionFixture,sessionEventFixture} from "../../../../fixtures/data/domain-data";
import type {AgentEventPage,AgentHistoryState,AgentSession,SessionEvent,SessionEventKind} from "@desktop/types/session";
import {useState} from "react";
import {useAgentHistory} from "@desktop/features/projects/useAgentHistory";
import {withSessionTranscript} from "@desktop/features/projects/history/historyReader";
import {AgentHistoryStatus} from "@desktop/features/chat/AgentHistoryStatus";
declare const window: Window & {calls:Record<string,unknown>[];releaseInitial:(()=>void)|null;rejectInitial:(()=>void)|null;releaseEarlier:(()=>void)|null;initialResult:AgentEventPage;
      holdNextRead:boolean;releaseHeld:(()=>void)|null;rejectHeld:(()=>void)|null;heldResult:AgentEventPage;
      historyPresentation:{showHistoricalMaterials:boolean;visibleIds:string[]};stops:number};
export function mountFixture(container: HTMLElement, search: string) {

const session = (id:string, route=1) => agentSessionFixture({id,projectId:"p", revision: route, status: "connected", adapter: "codex",
      providerSessionId: route===0 ? null : "provider-" + id + "-" + route,
      providerWorkspace: route===0 ? null : "/work"});
const message = (id:string, kind:SessionEventKind, content:string, sequence:number) => sessionEventFixture({eventId:id,kind,content,sequence});
const governance:SessionEvent = {eventId:"core-decision", kind:"humanCommand", source:"sdable",
      content:"Confirmed Definition", sequence:3, parts:[]};
const page = (messages:SessionEvent[], generation:number, governanceEvents:SessionEvent[]=[], history:AgentHistoryState={kind:"loaded"}):AgentEventPage => ({messages,messageRevisions:{}, beforeCursor:null,
      hasMore:false, historySnapshotGeneration:generation, history,
      governanceEvents, governanceReadThroughSequence:null,
      definitionSaveCommands: [], definitionSaveResults: []});
const presentation = new URLSearchParams(search).has("presentation");
const currentAnswer:SessionEvent = {eventId:"user-input:current",kind:"systemNotice",source:"sdable",sequence:4,
      content:"Human selected native option: Deny (deny-once). Provider execution is unverified.",parts:[]};
let permissionPending = presentation;
const permission = (sessionId:string):AgentInteractionRequest => ({requestId:"permission",sessionId,turnId:"active-turn",revision:1,
      processed:false,presentation:"modal",payload:{kind:"permission",arguments:{toolCall:{toolCallId:"tool-permission",title:"Current native permission"},
        options:[{optionId:"deny-once",name:"Deny",kind:"reject_once"}]}}});
window.holdNextRead=false;
window.releaseHeld=null;
window.rejectHeld=null;
window.stops=0;
window.calls=[];
window.releaseInitial=null;
window.rejectInitial=null;
window.releaseEarlier=null;
window.initialResult=page([
      message("provider-user","userMessage","Original user input",10),
      message("provider-answer","assistantMessage","Completed assistant answer",11)
    ],2,[governance]);
mockIPC(async (command,payload) => {const args=ipcArguments(payload);
      if (command==="read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture",sessionId: String(args.sessionId), interactions: permissionPending ? [permission(String(args.sessionId))] : []});
      if (command==="get_agent_interaction") return permissionPending ? [permission(String(args.sessionId))] : [];
      if (command==="list_session_messages") return {paused:false,error:null,messages:[]};
      if (command==="get_agent_permission_attention") return [];
      if (command==="respond_agent_interaction") {permissionPending=false;return currentAnswer;}
      if (command==="edit_interrupted_agent_message") throw new Error("Turn outcome is unknown");
      if (command!=="list_agent_events") throw new Error(command);
      window.calls.push(args);
      if(window.holdNextRead) {
        window.holdNextRead=false;
        return await new Promise((resolve,reject)=>{
          window.releaseHeld=()=>resolve(window.heldResult);
          window.rejectHeld=()=>reject(new Error("Retry history read failed"));
        });
      }
      if (args.beforeCursor==="older") return await new Promise(resolve=>{
        window.releaseEarlier=()=>resolve(page([message("older-answer","assistantMessage","Older assistant answer",10)],2,[governance]));
      });
      if (args.sessionId==="a" && window.calls.filter(call=>call.sessionId==="a").length===1)
        return await new Promise((resolve,reject)=>{
          window.releaseInitial=()=>resolve(window.initialResult);
          window.rejectInitial=()=>reject(new Error("Provider history read failed"));
        });
      if (args.sessionId==="a") return page([
        message("provider-user","userMessage","Original user input",10),
        message("provider-answer","assistantMessage","Completed assistant answer",11)
      ],2,[governance]);
      return page([message("other-answer","assistantMessage","Other session",0)],1);
    }, { shouldMockEvents: true });
function App() {
      const [id,setId]=useState("a");
      const [revision,setRevision]=useState(0);
      const [route,setRoute]=useState(search.includes("unbound") ? 0 : 1);
      const projectScope = useProjectScope("p");
      const history=useAgentHistory({projectScope,session:session(id,route),enabled:true,refreshKey:String(revision),
        visibleSessionId:()=>id,onGovernanceRead:async()=>{}});
      const applyTranscript=(transcript:AgentEventPage,source:AgentSession)=>withSessionTranscript(projectScope,session(id,route),
        async()=>({session:source,transcript}));
      window.historyPresentation={showHistoricalMaterials:history.showHistoricalMaterials,
        visibleIds:history.visibleGovernanceEvents.map(event=>event.eventId)};
      return <>
        <button onClick={()=>applyTranscript(page([],1,[governance],{kind:"establishing"}),session(id,route))}>Apply establishing materials</button>
        <button onClick={()=>history.recordGovernanceEvent(id,currentAnswer)}>Record current answer</button>
        <button onClick={()=>{window.holdNextRead=true;window.heldResult=window.initialResult;history.retry();}}>Await snapshot</button>
        <button onClick={()=>{window.heldResult=window.initialResult;window.holdNextRead=true;void history.loadEarlier();}}>Hold earlier</button>
        <button onClick={()=>applyTranscript(page([],2,[governance],{kind:"resumeOnly"}),session(id,route))}>Apply resume only</button>
        <button onClick={()=>applyTranscript(page([],2,[governance],{kind:"unavailable",reason:"Provider cannot replay",retryable:true}),session(id,route))}>Apply unavailable</button>

        <button onClick={()=>applyTranscript(page([],1,[governance],{kind:"notStarted"}),session("a"))}>Complete with Core page</button>
        <button onClick={()=>applyTranscript(page([
          message("new-answer","assistantMessage","Newer completed answer",1)
        ],3,[governance]),session("a"))}>Apply newer snapshot</button>
        <button onClick={()=>applyTranscript(page([
          message("provider-answer","assistantMessage","Updated assistant answer",11)
        ],2,[governance]),session("a"))}>Apply same snapshot update</button>
        <button onClick={()=>applyTranscript({ ...page([
          message("provider-answer","assistantMessage","Updated assistant answer",11)
        ],2,[{...governance,content:"New decision"}],{kind:"loaded"}),
          beforeCursor:"older",hasMore:true,definitionPlans: [planRecord("plan:fixture", "new-proposal", { fingerprint: "fingerprint:" + "new-proposal" })],
          definitionSaveCommands:[{commandId:"command:new",eventId:"human:new",lastError:null,basis:{changeRevision:1,workspaceHead:"fixture-head"},proposal:{eventId:"new-proposal",fingerprint:"fixture-proposal",review:{version:1,locale:"en-US",description:"Fixture definition",documents:{proposal:"proposal",specs:[],design:"design",tasks:"tasks"}}},actionExecutionId:"action:new",changeId:"change:new"}] },session("a"))}>Apply loaded metadata</button>
        <button onClick={()=>setRoute(0)}>Clear Provider binding</button>
        <button onClick={()=>setRoute(1)}>Bind Provider</button>
        <button onClick={()=>{
          setRoute(1);
          void applyTranscript(page([message("bound-answer","assistantMessage","Bound Provider answer",1)],3,[governance]),session("a",1));
        }}>Bind and apply page</button>

        <button onClick={()=>applyTranscript(page([
          message("bound-answer","assistantMessage","Bound Provider answer",1)
        ],3,[governance]),session("a",1))}>Apply bound page</button>

        <button onClick={()=>setRevision(value=>value+1)}>Refresh</button>
        <button onClick={()=>history.loadEarlier()}>Load earlier</button>
        <button onClick={()=>setId("b")}>Open B</button>
        <button onClick={()=>setId("a")}>Open A</button>
        <output data-testid="session">{id}</output>
        <output data-testid="history-state">{history.history?.kind ?? "loading"}</output>
        <output data-testid="has-more">{String(history.hasMore)}</output>
        <output data-testid="proposal">{history.definitionPlans?.[0]?.currentProposalEventId ?? "none"}</output>
        <output data-testid="save-commands">{history.definitionSaveCommands.map(command=>command.commandId).join(",")}</output>
        <output data-testid="show-historical-materials">{String(history.showHistoricalMaterials)}</output>
        {presentation ? <AssistantThread projectId="p" {...assistantThreadFixtureProps({
          composerIdentity:id,sessionId:id,locale:"en-US",agent:"codex",interactionActive:true,events:history.events,
          governanceEvents:history.visibleGovernanceEvents,onInteractionResponseRecorded:history.recordGovernanceEvent,
          turnError:{projectId:"project",sessionId:id,turnId:"fixture-turn",error:"Current execution failed"},
          threadFooter:<button onClick={()=>{window.stops++;}}>Stop current work</button>,
          historyContent:()=><AgentHistoryStatus history={history.history} readError={history.readError}
            governanceEvents={[]} locale="en-US" onRetry={history.retry}/>,
        })}/> : <>
          <AgentHistoryStatus history={history.history} readError={history.readError} governanceEvents={history.visibleGovernanceEvents}
            locale="en-US" onRetry={history.retry}/>
          <ol>{history.events.map(event=><li key={event.eventId}>{event.content}</li>)}</ol>
        </>}
      </>;
    }
return render(<App/>, { container });
}
