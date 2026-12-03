import { installReviewCommands } from "./ipc";
import { render } from "vitest-browser-react/pure";
import type { ReviewFixtureState } from "./state";
import { changeFixture, changeRuntimeFixture } from "../../../../fixtures/data/domain-data";
import type { ChangeStage } from "@desktop/types/change";
import { useState } from "react";
import { ChangeReviewEditor } from "@desktop/features/projects/ChangeReviewEditor";
import { ChangeLifecycleActions } from "@desktop/features/projects/ChangeLifecycleActions";
import { zhCN } from "@desktop/i18n/locales/zh-CN";
declare const window: Window & typeof globalThis & ReviewFixtureState;
export function mountFixture(container: HTMLElement) {
installReviewCommands();

window.savedDraft = {
  candidateBasis: "basis:7",
  revision: 7,
  comments: window.comments,
};
window.failRework = true;
window.failSave = false;
window.saveCalls = 0;
window.reworkCalls = [];
const requirements = ["r1", "r2", "r3"].map((id, index) => ({
  id,
  changeId: "change",
  kind: "openSpec" as const,
  spec: "fixture",
  operation: "added" as const,
  scenarios: [],
  contentFingerprint: id,
  content: "冻结需求 " + (index + 1),
}));
function App() {
  const [open, setOpen] = useState(false);
  const [epoch, setEpoch] = useState(0);
  window.remountReview = () => setEpoch(value => value + 1);
  const [stage, setStage] = useState<ChangeStage>("Ready");
  const [revision, setRevision] = useState(7);
  window.refreshDraft = () => setRevision((value) => value + 1);
  window.openRework = () => setOpen(true);
  window.setReadyStage = (next) => setStage(next);
  const change = changeFixture({
    projectId: "project",
    id: "change",
    candidateBasis: "basis:7",
    stage,
    revision,
    requirements,
    requirementKeys: requirements.map(requirement => requirement.id),
  });
  const runtime = changeRuntimeFixture({
    state:
      stage === "Ready"
        ? { stage: "ready", acceptance: { kind: "awaitingHuman" } }
        : stage === "Done"
          ? { stage: "done" }
          : {
              stage: "running",
              activity: { kind: "executing" },
              attention: null,
              notices: [],
            },
  });
  runtime.capabilities.rework = { status: "allowed" };
  return (
    <>
      <ChangeLifecycleActions
        change={change}
        t={zhCN}
        runtime={runtime}
        pendingOperation={null}
        deleting={false}
        draftRunnable={false}
        onDelete={() => {}}
        onStart={() => {}}
        onRecoverStartup={() => {}}
        onRework={() => setOpen(true)}
      />
      <span data-testid="stage">{stage}</span>
      <ChangeReviewEditor
        key={epoch}
        change={change}
        requirements={requirements}
        t={zhCN}
        dialogOpen={open}
        onCloseDialog={() => setOpen(false)}
        onRework={async (value) => {
          window.reworkCalls.push(value);
          if (window.failRework) throw Error("Goal 启动失败");
          setStage("Running");
          setOpen(false);
        }}
        renderRequirement={(_requirement, index, comment) => (
          <li>
            <strong>需求 {index + 1}</strong>
            {comment}
          </li>
        )}
      />
    </>
  );
}
return render(<App />, { container });
}
