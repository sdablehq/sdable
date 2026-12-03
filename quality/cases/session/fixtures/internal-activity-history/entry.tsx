import "@desktop/styles/appearance.scss";
import type { AgentTurn, SessionEvent, SessionMessagePart } from "@desktop/types/session";
import type { Locale } from "@desktop/i18n/locales";
import { agentTurnFixture } from "../../../../fixtures/data/domain-data.ts";
type ActivityState = {parts:SessionMessagePart[];active:boolean;phase?:AgentTurn["phase"];events?:SessionEvent[];locale?:Locale;composerIdentity?:string;sessionId?:string;adapter?:string};
declare const window:Window & {updateActivity:(value:ActivityState)=>void};
import {useState} from "react";
      import {createRoot} from "react-dom/client";
      import {AssistantThread} from "@desktop/features/chat/AssistantThread";
      import "@desktop/styles/app.scss";
      function Harness() {
        const [state,setState] = useState<ActivityState>(()=>JSON.parse(localStorage.getItem("activity-state") || '{"parts":[],"active":true}'));
        window.updateActivity = value => {localStorage.setItem("activity-state",JSON.stringify(value));setState(value);};
        const now = Date.now();
        const turn = agentTurnFixture({id:"t",sessionId:"s",eventId:"a",phase:state.phase ?? (state.active?"streaming":"terminal"),outcome:state.active?null:"completed",status:state.active?"running":"completed",startedAtMs:now-5000,finishedAtMs:state.active?null:now});
        const labels = {"emptyLabel":"emptyLabel","inputPlaceholder":"inputPlaceholder","sendLabel":"sendLabel","thinkingLabel":"thinkingLabel","planLabel":"planLabel","toolRunningLabel":"toolRunningLabel","toolCompleteLabel":"toolCompleteLabel","toolStoppedLabel":"toolStoppedLabel","stopLabel":"stopLabel","editLabel":"editLabel","editCancelLabel":"editCancelLabel","agentLabel":"agentLabel","reasoningEffortLabel":"reasoningEffortLabel","speedLabel":"speedLabel","standardSpeedLabel":"standardSpeedLabel","fastSpeedLabel":"fastSpeedLabel","permissionModeLabel":"permissionModeLabel","requestApprovalLabel":"requestApprovalLabel","approveForMeLabel":"approveForMeLabel","fullAccessLabel":"fullAccessLabel","attachmentLabel":"attachmentLabel","removeAttachmentLabel":"removeAttachmentLabel","copyLabel":"copyLabel"};
        return <AssistantThread {...labels} events={state.events ?? [{eventId:"a",sequence:1,kind:"assistantMessage",content:"",parts:state.parts}]} turn={turn} turns={[turn]} isRunning={state.active} locale={state.locale ?? "zh-CN"} composerIdentity={state.composerIdentity ?? "fixture"} sessionId={state.sessionId} composerKey={state.composerIdentity ?? "fixture"} permissionModes={[]} permissionMode="approveForMe" onPermissionModeChange={()=>{}} agents={[]} agent={state.adapter ?? "codex"} models={[]} onAgentChange={()=>{}} />;
      }
      createRoot(document.getElementById("root")!).render(<Harness/>);
