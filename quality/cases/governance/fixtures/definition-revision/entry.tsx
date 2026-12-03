import { render } from "vitest-browser-react/pure";
import type { Change } from "@desktop/types/change";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type { Dispatch, SetStateAction } from "react";
import type { AgentInteractionRequest } from "@desktop/types/agentInteraction";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { mockIPC } from "@tauri-apps/api/mocks";
import { changeFixture } from "../../../../fixtures/data/domain-data.ts";
import { useState } from "react";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { DefinitionRevisionPanel } from "@desktop/features/projects/DefinitionRevisionPanel";
import { locales } from "@desktop/i18n/locales";
declare const window: Window & {
  calls: {command:string;args:InvokeArgs|undefined}[]; requests: AgentInteractionRequest[]; rejectRequest: boolean;
  updateChange: Dispatch<SetStateAction<Change>>;
};
export function mountFixture(container: HTMLElement) {


const initial = changeFixture({id:"c", projectId:"p", stage:"Running", revision:4, description:"Original target"});
window.calls = [];
window.requests = [];
window.rejectRequest = false;
mockIPC(async (command,args) => {
  if(command==="read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture", changeId: "c", interactions: structuredClone(window.requests) });
  if(command==="get_projection_invalidation_revision") return 1;
  if(command!=="revise_running_definition") return null;
  window.calls.push({command,args});
  if(window.rejectRequest) return {code:1,message:"Stale or still writing",data:null};
  window.requests = []; window.updateChange({...initial,revision:8});
  return {...initial,revision:8};
}, { shouldMockEvents: true });
function Harness() {
  const [change,setChange] = useState(initial);
  window.updateChange = setChange;
  return <DefinitionRevisionPanel key={change.id} change={change} t={locales["en-US"]} mode="edit"/>;
}
return render(<ErrorNotifications><Harness/></ErrorNotifications>, { container });
}
