import { render } from "vitest-browser-react/pure";
import type { ActionExecution } from "@desktop/types/action";
import type { AcceptExecution, AcceptProgress } from "@desktop/types/change";
import type { AcceptObservation } from "@desktop/types/acceptObservation";
import { actionExecutionFixture } from "../../../../fixtures/data/domain-data";
import { fixture } from "./state";
import { executeAcceptClosureForce } from "@desktop/features/projects/acceptExecution";
import { getAcceptProgress } from "@desktop/lib/desktop";
import { mergeAcceptObservation } from "@desktop/features/projects/acceptObservation";
import { useState } from "react";
import { presentAction } from "@desktop/features/actions/actionPresentation";
import { ActionExecutionDialog } from "@desktop/features/actions/ActionExecutionDialog";
export interface State {
  actions: ActionExecution[]; results: AcceptProgress[]; execution: AcceptExecution | null;
  progress: AcceptProgress | null; requests: Record<string, string>;
  observations: Record<string, AcceptObservation>;
}
export function mountFixture(container: HTMLElement) {

const action = actionExecutionFixture({ projectId: "project", changeId: "change", id: "action", sourceCommandId: "command", kind: "acceptChange", presentation: "dialog", status: "active", startedAtMs: 1, updatedAtMs: 2, steps: [], outputs: [] });
const execution: AcceptExecution = { projectId: "project", changeId: "change", commandId: "command", executionId: "worker", step: null, stopping: false, stopFailure: null };
fixture.stops = [];
fixture.recoveries = [];
fixture.accepts = [];
fixture.forces = [];
fixture.reads = [];
fixture.forceArgs = [];
function App() {
  const [state, setState] = useState<State>({ actions: [action], results: [], execution, progress: null, requests: {}, observations: {} });
  fixture.publish = patch => setState(value => {
    const next = { ...value, ...patch };
    if (!patch.observations) for (const progress of [...(patch.results ?? []), ...(patch.progress ? [patch.progress] : [])]) {
      next.observations = mergeAcceptObservation(next.observations, { progress, requestCommandId: next.requests[progress.commandId] ?? progress.commandId, actionExecution: null, closingState: "notClosing", closingObservation: null, observationRevision: ++fixture.observationRevision });
    }
    return next;
  });
  fixture.action = action; fixture.execution = execution;
  fixture.observePair = view => setState(value => ({ ...value, observations: mergeAcceptObservation(value.observations, view) }));
  return <>
    <ActionExecutionDialog executions={state.actions} locale="zh-CN" onOpenDiagnostics={() => {}}
      acceptObservations={Object.values(state.observations)} acceptRequestFor={id => state.requests[id] ?? id}
      pendingAcceptCommands={[]}
      onRefreshAccept={async command => { const view = await getAcceptProgress(command.projectId,command.changeId,command.commandId); if(view) fixture.observePair(view); }}
      onForceAccept={async view => { await executeAcceptClosureForce({projectId:view.progress.projectId,id:view.progress.changeId,revision:4},view.closingObservation?.remaining??[],"basis changed",next=>fixture.observePair(next),()=>{}); }}
      acceptExecutionFor={id => state.execution?.commandId === id ? state.execution : null}
      renderAcceptRecovery={(projectId, changeId) => <button onClick={() => fixture.recoveries.push([projectId, changeId])}>恢复原验收</button>} />
  </>;
}
fixture.startOperation = (commandId = "command") => presentAction({ projectId: "project", changeId: "change", commandId });
fixture.observationRevision = 0;
return render(<App />, { container });
}
