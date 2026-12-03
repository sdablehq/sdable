import { render } from "vitest-browser-react/pure";
import type { Requirement } from "@desktop/types/change";
import type {
  EvidenceRecord,
  EvidenceBinding,
  EvidenceKind,
} from "@desktop/types/evidence";
import { changeFixture } from "../../../../fixtures/data/domain-data";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import type { ComponentProps } from "react";
import { useState } from "react";
import { ChangeVerification } from "@desktop/features/projects/ChangeVerification";
import { EvidenceOriginalDialog } from "@desktop/features/projects/EvidenceOriginalDialog";
import { locales } from "@desktop/i18n/locales";
import "@desktop/styles/app.scss";
import "@desktop/styles/button-surfaces.scss";
import "@desktop/features/projects/changeActivityStatus.scss";
type Call = { command: string; args: Record<string, unknown> };
declare const window: Window &
  typeof globalThis & {
    data: Pick<
      ComponentProps<typeof ChangeVerification>,
      "requirements" | "evidence" | "evidenceBindings" | "requirementEvidence"
    >;
    calls: Call[];
    pending: {
      resolve: (value: string) => void;
      reject: (error: Error) => void;
      args: Record<string, unknown>;
    }[];
    hold: boolean;
    longOriginal: boolean;
    refresh: () => void;
    ready: (value: boolean) => void;
  };
export function mountFixture(container: HTMLElement) {


const requirement = (id: string): Requirement => ({
  id,
  changeId: "change",
  kind: "openSpec",
  spec: "proof",
  operation: "added",
  content: "Original promise " + id,
  scenarios: ["Original scenario " + id],
  contentFingerprint: id,
});
const evidence = (
  id: string,
  summary: string | null,
  kind: EvidenceKind = "terminal",
): EvidenceRecord => ({
  id,
  projectId: "project",
  changeId: "change",
  attemptId: "attempt",
  observerSession: "worker",
  source: "agentReport",
  kind,
  contentHash: id,
  summary,
  content: "reference:" + id,
});
const binding = (
  id: string,
  evidenceId: string,
  requirementKey: string,
): EvidenceBinding => ({
  id,
  evidenceId,
  requirementKey,
  applicabilityRationale: "Full rationale " + id,
  limitations: ["Native and real Agent remain unverified " + id],
  source: "agentReport",
  materialBasis: "basis",
});
window.data = {
  requirements: [requirement("r1"), requirement("r2")],
  evidence: [
    evidence(
      "e1",
      "Only browser tests passed; native and real Agent remain unverified.",
    ),
    evidence("e2", null, "text"),
    evidence("unbound", "Unbound observation"),
  ],
  evidenceBindings: [
    binding("b1", "e1", "r1"),
    binding("b2", "e2", "r1"),
    binding("b3", "e1", "r2"),
  ],
  requirementEvidence: [
    {
      requirementKey: "r1",
      bindingIds: ["b1", "b2"],
      evidenceIds: ["e1", "e2"],
      status: "notApproved",
      reviewSummary: "Missing native recovery and real Agent evidence.",
      reviewReason: "Full review reason r1",
      evidenceFeedback: [{ bindingId: "b1", reason: "Full feedback only b1" }],
    },
    {
      requirementKey: "r2",
      bindingIds: ["b3"],
      evidenceIds: ["e1"],
      status: "approved",
      reviewSummary: "Observed browser behavior passed.",
      reviewReason: "Full review reason r2",
      evidenceFeedback: [{ bindingId: "b3", reason: "Separate feedback b3" }],
    },
  ],
};
window.calls = [];
window.pending = [];
window.hold = false;
mockIPC(
  (command, payload) => {
    const args = ipcArguments(payload);
    window.calls.push({ command, args });
    if (command === "get_change_review")
      return Promise.resolve({
        candidateBasis: "candidate",
        comments: { requirements: {}, overall: "" },
        revision: 1,
      });
    if (command === "get_evidence_original")
      return window.hold
        ? new Promise((resolve, reject) =>
            window.pending.push({ resolve, reject, args }),
          )
        : Promise.resolve(
            "Original terminal output " +
              stringArgument(args, "evidenceId") +
              (window.longOriginal
                ? "\n" + "Recorded line  \n".repeat(40)
                : ""),
          );
    return Promise.reject("Unexpected " + command);
  },
  { shouldMockEvents: true },
);
function Harness() {
  const [record, setRecord] = useState<EvidenceRecord | null>(null);
  const [, setRevision] = useState(0);
  const [ready, setReady] = useState(false);
  const [reviewOpen, setReviewOpen] = useState(false);
  window.refresh = () => setRevision((x) => x + 1);
  window.ready = setReady;
  return (
    <main
      className="execution-workspace stage-book__page-scroll"
      style={{ height: 720, overflow: "auto", display: "block" }}
    >
      {ready && <button onClick={() => setReviewOpen(true)}>Rework</button>}
      <ChangeVerification
        reworkDialogOpen={reviewOpen}
        onCloseReworkDialog={() => setReviewOpen(false)}
        key={ready ? "ready" : "running"}
        {...window.data}
        locale="en-US"
        t={locales["en-US"]}
        change={changeFixture({
          id: "change",
          projectId: "project",
          stage: ready ? "Ready" : "Running",
          attemptId: "attempt",
          candidateBasis: "candidate",
          requirements: window.data.requirements,
        })}
        bindingStates={[]}
        evidenceKindLabel={(kind) =>
          ({
            text: "Text",
            terminal: "Terminal",
            image: "Image",
            code: "Code",
          })[kind]
        }
        onViewEvidence={setRecord}
        {...(ready ? { onReworkReview: async () => {} } : {})}
      />
      {record && (
        <EvidenceOriginalDialog
          record={record}
          t={locales["en-US"]}
          onClose={() => setRecord(null)}
        />
      )}
    </main>
  );
}
return render(<Harness />, { container });
}
