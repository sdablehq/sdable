import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import type {ComponentProps} from "react";
import {assistantThreadFixtureProps} from "../../../../fixtures/data/assistant-thread";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";
import { ProjectSessionRail } from "@desktop/features/projects/ProjectSessionRail";
import { locales } from "@desktop/i18n/locales";
declare const window: Window & {calls:string[];settingsOpened:number};
export function mountFixture(container: HTMLElement, search: string) {
mockIPC(async command => {
  if (command === "get_projection_invalidation_revision") return 1;
  if (command === "get_project_session_page") return { sessions: [], nextCursor: null };
  if (command === "get_session_rail_changes") return { items: [], nextCursor: null, sessions: [] };
  if (command === "read_session_realtime_snapshot") return { epoch: "fixture", sequence: 0, sessionId: null, changeId: null, queues: [], interactions: [], permissionAttention: [], connectionStates: {}, definition: { sessionRevision: 0, changeRevision: 0 }, activity: [] };
  throw new Error(`Unexpected Host IPC: ${command}`);
}, { shouldMockEvents: true });
const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
const t = locales[locale];
const labels = assistantThreadFixtureProps();
const noop = () => {};
const railDefaults:ComponentProps<typeof ProjectSessionRail>={projectId:"fixture",activeSpace:"changes",behaviorSpace:null,sessions:[],initializedSessions:[],behaviorSessions:[],selectedChangeId:null,connectedSessionId:null,changeOrder:[],sessionOrder:{},collapsedChanges:{},expandedChanges:{},t,intentReady:()=>false,agentConfigurationRequired:true,onConfigureAgent:noop,openPendingOverallSession:noop,openPendingBehaviorSession:noop,openNewSession:noop,selectBehaviorSession:noop,selectOverallSession:noop,selectProjectSession:noop,selectRailChange:noop,selectRailSession:noop,toggleCollapsed:noop,toggleExpanded:noop,startChangeDrag:noop,startSessionDrag:noop,enterChangeDrag:noop,enterSessionDrag:noop,dropChange:noop,dropSession:noop,endDrag:noop,startNewSessionPointer:noop,moveNewSessionPointer:noop,finishNewSessionPointer:noop,cancelNewSessionPointer:noop};
function Harness() {
      window.calls = [];
      window.settingsOpened = 0;
      return <div style={{ padding: "20px", maxWidth: "820px" }}>
        <AssistantThread {...labels} events={[]} locale={locale} composerIdentity="draft:none" composerKey="fixture-input"
          agents={[]} agent="codex" onAgentChange={noop} models={[]} model="" modelSelectionEnabled={true}
          permissionModes={["requestApproval", "approveForMe", "fullAccess"]} permissionMode="requestApproval" onPermissionModeChange={noop}
          connectionRequired={true} configureAgentLabel={t.composerConfigureAgent} onConfigureAgent={() => { window.settingsOpened += 1; }}
          composerNotice={<div className="agent-connection-notice" role="status"><span className="agent-connection-notice__state">{t.composerAgentUnavailable}</span></div>}
          onSend={() => { window.calls.push("send"); return Promise.resolve({ kind: "accepted" }); }} />
        <div style={{ height: "24px" }} />
        <ProjectSessionRail {...railDefaults} activeSpace="changes" behaviorSpace={null} sessions={[]} initializedSessions={[]} behaviorSessions={[]}
          selectedChangeId={null} connectedSessionId={null} changeOrder={[]} sessionOrder={{}} collapsedChanges={{}} expandedChanges={{}} t={t}
          intentReady={() => false} agentConfigurationRequired={true} onConfigureAgent={() => { window.settingsOpened += 1; }}
          openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop}
          selectOverallSession={noop} selectProjectSession={noop} selectRailChange={noop} selectRailSession={noop} toggleCollapsed={noop} toggleExpanded={noop}
          startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop} enterSessionDrag={noop} dropChange={noop} dropSession={noop} endDrag={noop}
          startNewSessionPointer={noop} moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
      </div>;
    }
return render(<Harness />, { container });
}
