import type { AcceptExecution, AcceptProgress, Attempt, Change, ChangeSummary } from "./change.ts";
import type { AgentSession } from "./session.ts";
import type { CandidateGate, CandidateGateResult, CandidateRecord } from "./candidate.ts";
import type { EvidenceBinding, EvidenceRecord } from "./evidence.ts";
import type { EvidenceReviewSummary } from "./evidenceReview.ts";

export type SessionViewId = "definition-plan" | "subsessions" | "ideas";

export interface SessionProjection {
  sessionViews: SessionViewId[];
  session: AgentSession;
  eventCount: number;
  unreadCount: number;
  activeTurn: boolean;
  evidenceReview?: {
    requesterSessionId: string | null;
    readyRequestId: string | null;
    order: number | null;
    status: EvidenceReviewSummary["status"];
  } | null;
  workRound?: {
    historical: boolean;
    commandsIntercepted: boolean;
  } | null;
}

export interface ChangeReadProjection {
  attempt: Attempt | null;
  recordedBasis: string | null;
  recordedReview?: boolean;
  candidate: CandidateRecord | null;
  gateResult: CandidateGateResult | null;
  evidence: EvidenceRecord[];
  evidenceBindings: EvidenceBinding[];
  requirementEvidence: { requirementKey: string; evidenceIds: string[]; bindingIds: string[]; status: "unverified" | "notApproved" | "approved"; reviewSummary: string | null; reviewReason: string | null; evidenceFeedback: { bindingId: string; reason: string }[] }[];
  bindings: { bindingId: string; stale: boolean | null; missingRationale: boolean }[];
}

export interface ChangeProjection {
  actionExecutions: import("./action.ts").ActionExecution[];
  actionApplicability: import("./action.ts").ActionApplicability[];
  acceptObservation?: import("./acceptObservation.ts").AcceptObservation | null;
  attempt: Attempt | null;
  workspacePath: string | null;
  change: Change;
  integrity: ChangeRuntimeIntegrity;
  state: ChangeRuntimeState;
  capabilities: ChangeRuntimeCapabilities;
  acceptProgress: AcceptProgress | null;
  acceptExecution: AcceptExecution | null;
  cleanupProgress?: import("./cleanup.ts").CleanupProgress | null;
}

export type ChangeVerificationRead = { projection: ChangeReadProjection; diagnostic: unknown };

export type ChangeRuntimeViolation =
  | { kind: "missingAttempt"; attemptId: string }
  | { kind: "attemptProjectMismatch"; attemptId: string }
  | { kind: "attemptChangeMismatch"; attemptId: string }
  | { kind: "attemptWorkspaceMismatch"; attemptId: string }
  | { kind: "attemptNotBound"; attemptId: string; state: Attempt["state"] }
  | { kind: "multipleActiveImplementations"; executionIds: string[] }
  | { kind: "activeImplementationOutsideRunning" }
  | { kind: "executionStateOutsideRunning"; stage: Change["stage"]; executionState: Change["executionState"] }
  | { kind: "requiredAttemptMissing"; stage: Change["stage"] }
  | { kind: "missingEffectReceipt"; receiptId: string }
  | { kind: "effectReceiptChangeMismatch"; receiptId: string };

export type ChangeRuntimeIntegrity =
  | { status: "healthy" }
  | { status: "inconsistent"; violations: ChangeRuntimeViolation[] };

export type RunningRuntimeActivity =
  | { kind: "executing" }
  | { kind: "idle" }
  | { kind: "startupActive" }
  | { kind: "recoverableStartup" }
  | { kind: "inconsistent" };

export type ReadyRuntimeActivity =
  | { kind: "awaitingHuman" }
  | { kind: "integrating"; commandId: string }
  | { kind: "finalizing"; commandId: string }
  | { kind: "recoverable"; commandId: string };

export type ChangeRuntimeState =
  | { stage: "draft"; activity: "editable" | "recoverablePreparation" | "startupActive" | "recoverableStartup" }
  | { stage: "running"; activity: RunningRuntimeActivity; attention: { interactionIds: string[] } | null; notices: ("attention" | "running")[] }
  | { stage: "ready"; acceptance: ReadyRuntimeActivity }
  | { stage: "done" }
  | { stage: "cancelled" };

export type ChangeRuntimeBlocker =
  | "inconsistentRuntime"
  | "draftPreparationRecoveryRequired"
  | "acceptInProgress"
  | "acceptRecoveryRequired"
  | "attentionRequired"
  | "executionInProgress"
  | "cleanupPending"
  | "workspaceRecoveryRequired"
  | "changeCommitPending";

export type CapabilityDecision =
  | { status: "allowed" }
  | { status: "satisfied" }
  | { status: "busy"; reason: ChangeRuntimeBlocker }
  | { status: "blocked"; reason: ChangeRuntimeBlocker }
  | { status: "notApplicable" };

export interface ChangeRuntimeCapabilities {
  editDraft: CapabilityDecision;
  editRuntimeSelection: CapabilityDecision;
  materializeDefinition: CapabilityDecision;
  approveAndRun: CapabilityDecision;
  stop: CapabilityDecision;
  resume: CapabilityDecision;
  remove: CapabilityDecision;
  rework: CapabilityDecision;
  accept: CapabilityDecision;
  recoverAccept: CapabilityDecision;
  completeAccept: CapabilityDecision;
  delete: CapabilityDecision;
  beginImplementation: CapabilityDecision;
  requestReady: CapabilityDecision;
  reportBlocker: CapabilityDecision;
}

export interface ChangeRuntimeView {
  acceptObservation?: import("./acceptObservation.ts").AcceptObservation | null;
  attempt: Attempt | null;
  workspacePath: string | null;
  state: ChangeRuntimeState;
  integrity: ChangeRuntimeIntegrity;
  capabilities: ChangeRuntimeCapabilities;
  acceptProgress: AcceptProgress | null;
  acceptExecution: AcceptExecution | null;
  cleanupProgress?: import("./cleanup.ts").CleanupProgress | null;
}

export interface ProjectProjection {
  attemptServices: import("./runtime.ts").AttemptServiceBinding[];
  previewCaptures: import("./runtime.ts").RegisteredPreviewCapture[];
  projectId: string;
  revision: number;
  changes: (BoardCard | ChangeSummaryProjection)[];
  nextCursor?: string | null;
  matchedCount: number;
  totalCount: number;
  hasStoppableChanges?: boolean;
  sessions: SessionProjection[];
  candidateGate: CandidateGate | null;
}

export type WorkRoundRole = "worker" | "reviewer" | "closed";
export type WorkRoundExpectedOutcome = "readyOrBlockerCommand" | "independentReview" | "formalReview";

export type WorkRoundBlockerScope = { changeId: string; attemptId: string; roundId: string };
export type WorkRoundBlockerDecision = { kind: "handled"; resolution: string } | { kind: "ignored" };
export type WorkRoundBlocker = WorkRoundBlockerScope & {
  id: string;
  originTurnId: string;
  content: { title: string; explanation: string; humanAction: string };
  revision: number;
  decision: WorkRoundBlockerDecision | null;
};

export type PendingWorkRoundBlockers = {
  count: number;
  firstId: string;
  firstTitle: string;
  workerSessionId: string;
};

export type WorkRoundListReview = {
  roundId: string;
  submissionOrdinal: number;
  approved: boolean | null;
};

export type WorkRoundListSummary = {
  playing: boolean;
  pauseReason?: string | null;
  executorWait?: "waiting" | "needsAction" | null;
  working: boolean;
  awaitingHuman: boolean;
  pendingBlockers?: PendingWorkRoundBlockers | null;
  round: {
    roundId: string;
    ordinal: number;
    role: WorkRoundRole;
    expectedOutcome: WorkRoundExpectedOutcome;
    outcome: string | null;
  } | null;
  latestReview?: WorkRoundListReview | null;
  latestSessionId?: string | null;
  workerSessionId?: string | null;
  lastActiveSessionId?: string | null;
  boundSessionIds: string[];
};

export type ChangeSummaryProjection = Omit<ChangeProjection, "attempt" | "change" | "acceptProgress" | "acceptObservation" | "actionExecutions" | "actionApplicability" | "workspacePath"> & { change: ChangeSummary; workspacePath?: string | null; workRound?: WorkRoundListSummary | null };

export type ChangeRuntimeSummary = Omit<ChangeRuntimeView, "attempt" | "acceptProgress" | "acceptObservation">;

export type RequirementSummary = {
  approved: number;
  notApproved: number;
  unverified: number;
};

export type ChangeRequirementSummary = {
  changeId: string;
  revision: number;
  candidateBasis: string | null;
  reviewRevision: number;
  summary?: RequirementSummary | null;
};

export type BoardCard = {
  initiative?: { initiativeId: string; number: number; title: string };
  change: import("./change.ts").BoardChange;
  workRound?: Pick<WorkRoundListSummary, "playing" | "working" | "awaitingHuman" | "pendingBlockers" | "executorWait"> | null;
};
