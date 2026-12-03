import { render } from "vitest-browser-react/pure";
import { useEffect, useState } from "react";
import type { AcceptExecution, AcceptProgress } from "@desktop/types/change";
import type { ChangeRuntimeView } from "@desktop/types/projection";
import type { ActionExecution } from "@desktop/types/action";
import type { AcceptDialogTarget } from "@desktop/features/projects/acceptancePresentation";
import { AcceptanceSummary } from "@desktop/features/projects/AcceptanceSummary";
import { ActionExecutionDialog } from "@desktop/features/actions/ActionExecutionDialog";
import { zhCN } from "@desktop/i18n/locales/zh-CN";
import { changeRuntimeFixture, actionExecutionFixture } from "../../../../fixtures/data/domain-data";
import { fixture } from "./state";

export function mountFixture(container: HTMLElement) {
fixture.stops = [];
fixture.stopRequests = [];
fixture.recoveries = [];
const execution: AcceptExecution = { projectId: "project", changeId: "change", commandId: "same-command", executionId: "execution-7", stopFailure: null, step: "commitWorktree", stopping: false };
const progress: AcceptProgress = { revision: 1, projectId: "project", changeId: "change", commandId: "same-command", done: false, failed: false, failure: null, steps: [
  { receiptId: null, step: "archiveOpenSpec", state: "completed", result: "已归档", error: null },
  { receiptId: null, step: "commitWorktree", state: "active", result: null, error: null },
] };
const action = actionExecutionFixture({ id: "accept-action", projectId: "project", changeId: "change", sourceCommandId: "same-command", kind: "acceptChange", status: "active", presentation: "none", steps: [] });
function App() {
  const [runtime, setRuntime] = useState<ChangeRuntimeView>(changeRuntimeFixture({ state: { stage: "ready", acceptance: { kind: "integrating", commandId: execution.commandId } }, acceptExecution: execution, acceptProgress: progress }));
  const [visible, setVisible] = useState(true);
  const [actions, setActions] = useState<ActionExecution[]>([action]);
  const [inspection, setInspection] = useState<AcceptDialogTarget | null>(null);
  const source = runtime.acceptExecution ?? runtime.acceptProgress;
  useEffect(() => setInspection(null), [source?.projectId, source?.changeId]);
  fixture.showPanel = setVisible;
  fixture.publish = patch => setRuntime(current => ({ ...current, ...patch }));
  fixture.publishActions = setActions;
  fixture.progress = progress; fixture.execution = execution; fixture.action = action;
  return visible ? <>
    <AcceptanceSummary runtime={runtime} actions={actions} t={zhCN} onViewDetails={setInspection} />
    <section aria-label="代码复核">代码复核</section>
    <ActionExecutionDialog executions={actions} locale="zh-CN" onOpenDiagnostics={() => {}}
      inspection={inspection && (!source || inspection.projectId === source.projectId && inspection.changeId === source.changeId) ? inspection : null}
      onCloseInspection={() => setInspection(null)}
      acceptExecutionFor={id => runtime.acceptExecution?.commandId === id ? runtime.acceptExecution : null}
      acceptObservations={runtime.acceptProgress ? [{ requestCommandId: runtime.acceptProgress.commandId, progress: runtime.acceptProgress, actionExecution: null, closingState: "notClosing", closingObservation: null, observationRevision: runtime.acceptProgress.revision }] : []}
      renderAcceptRecovery={(projectId, changeId) => <button onClick={() => fixture.recoveries.push([projectId, changeId])}>恢复原验收</button>} />
  </> : null;
}
return render(<App />, { container });
}
