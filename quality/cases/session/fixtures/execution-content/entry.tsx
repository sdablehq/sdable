import { render } from "vitest-browser-react/pure";
import type { ActionExecution } from "@desktop/types/action";
import { useState } from "react";
import { ExecutionProgress } from "@desktop/features/actions/ExecutionProgress";
import { ActionExecutionCard } from "@desktop/features/chat/ActionExecutionCard";
declare global {
  interface Window {
    executionContentFixture: {
      damage: () => void;
    };
  }
}
export function mountFixture(container: HTMLElement) {

const base = {
  projectId: "p", changeId: "c", domain: "preview", actor: { kind: "human" }, title: "Preview", presentation: "dialog",
  startedAtMs: 1000, updatedAtMs: 4000, deadlineAtMs: 10000, recoverable: false, outputs: [], revision: 1, resultSourceTurnId: null,
} satisfies Partial<ActionExecution>;
const first: ActionExecution = {
  ...base, id: "first", kind: "startPreview", status: "failed", blocker: "actionExecution.failed",
  steps: [{ key: "root", status: "failed", detail: "Recorded startup failure", dependsOn: [] },
    { key: "service:web", status: "pending", dependsOn: ["root"] }],
};
const second: ActionExecution = {
  ...base, id: "second", kind: "stopPreview", status: "completed", startedAtMs: 5000, updatedAtMs: 7000,
  steps: [{ key: "stop", status: "completed", dependsOn: [] }],
};
const completedWithFailure: ActionExecution = { ...second, id: "completed-failed-step", steps: [{ key: "stop", status: "failed", detail: "Recorded cleanup failure" }] };
const completedWithBlocker: ActionExecution = { ...second, id: "completed-blocker", blocker: "Recorded blocker" };
const completedWithHumanBlocker: ActionExecution = { ...second, id: "completed-human-blocker", blocker: "Manual follow-up" };
function App() {
  const [records, setRecords] = useState<[ActionExecution, ActionExecution]>([first, second]);
  window.executionContentFixture = {
    damage: () => setRecords(([a, b]) => [{ ...a, revision: 2, steps: [
      { key: "root", status: "failed", detail: "Still recorded", dependsOn: ["missing"] },
      { key: "service:web", status: "pending", dependsOn: ["root"] },
    ] }, b]),
  };
  return <>
    <div data-testid="recorded-progress"><ExecutionProgress execution={records[0]} locale="en-US" /></div>
    <div data-testid="recorded-chat"><ActionExecutionCard execution={records[0]} locale="en-US" /></div>
    <div data-testid="ordinary-completed"><ActionExecutionCard execution={second} locale="en-US" collapseCompleted /></div>
    <div data-testid="completed-failed-step"><ActionExecutionCard execution={completedWithFailure} locale="en-US" collapseCompleted /></div>
    <div data-testid="completed-blocker"><ActionExecutionCard execution={completedWithBlocker} locale="en-US" collapseCompleted /></div>
    <div data-testid="completed-human-blocker"><ActionExecutionCard execution={completedWithHumanBlocker} locale="en-US" collapseCompleted /></div>
  </>;
}
return render(<App />, { container });
}
