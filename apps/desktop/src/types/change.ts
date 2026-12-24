import type { CheckItem } from "./checks.ts";
import type { GitObservation, ManagedWorktreeObservation } from "./project.ts";
import type { OpenSpecRuntimeStatus } from "./semantics.ts";

export type ChangeStage = "Draft" | "Running" | "Ready" | "Done" | "Cancelled";
export type ExecutionState = "idle" | "active";
export type WorkspaceState = "planned" | "active" | "removed";

export interface ChangeWorkspace {
  id: string | null;
  state: WorkspaceState;
  baseRef: string | null;
  baseHead: string | null;
  revision: number;
}

export interface DraftGitObservation {
  refName: string;
  commit: string;
}

export interface ChangeGitCommit {
  commit: string;
  summary: string;
  current: boolean;
  observed: boolean;
}

export interface ChangeGitGraph {
  refName: string;
  observationCommit: string;
  currentCommit: string;
  dirty: boolean;
  observationReachable: boolean;
  commitsAhead: number | null;
  truncated: boolean;
  commits: ChangeGitCommit[];
}

export type DefinitionReference = { original: Original; requirements: string[] };

export interface DefinitionDocuments {
  references?: DefinitionReference[];
  proposal: string;
  design: string;
  specs: { capability: string; content: string }[];
  tasks: string;
  contexts?: { context: string; content: string }[];
  files?: { path: string; content: string }[];
}

export interface DefinitionRevisionProposal {
  title?: string;
  description?: string;
  documents?: DefinitionDocuments;
  review?: {
    previousTitle?: string;
    previousDescription?: string;
    previousDocuments?: DefinitionDocuments;
    impact: { titleChanged: boolean; descriptionChanged: boolean; documentsChanged: boolean; definitionChanged: boolean };
  };
}

export interface DefinitionRevision {
  revision: number;
  baseFrozenRevision: number | null;
  approved: boolean;
  proposal: DefinitionRevisionProposal | null;
  planId?: string | null;
  versionId?: string | null;
}

export type Original = { space?: string | undefined; version: string; manifest: string };
export type Commitment = { key: string; content: string; scenarios: string[]; versions: string[] };
export type LegacyScope = {
  plan: string;
  materials: Original[];
  requirements: Commitment[];
  revision?: {kind: "proposed"; text: string} | {kind: "markdown"; path: string; original: string; text: string} | undefined;
};

export interface Change {
  draftOriginals?: Original[];
  legacyScope?: LegacyScope | null;
  definitionRevision?: DefinitionRevision | null;
  id: string;
  projectId: string;
  title: string;
  stage: ChangeStage;
  createdAtMs: number | null;
  stageEnteredAtMs: number | null;
  stageEntryTimes?: Partial<Record<ChangeStage, number>>;
  executionState: ExecutionState;
  revision: number;
  attemptId: string | null;
  description: string;
  specKeys: string[];
  specImpacts: SpecImpact[];
  requirementKeys: string[];
  requirements: Requirement[];
  principleKeys: string[];
  contextChangeIds: string[];
  destinationRef: string | null;
  frozenDefinition: FrozenDefinition | null;
  candidateBasis: string | null;
  openSpecChangeName: string | null;
  workspace: ChangeWorkspace;
  observation: DraftGitObservation | null;
  definitionDocuments?: DefinitionDocuments | null;
  definitionFingerprint: string | null;
  predecessorChangeId: string | null;
}

export type RequirementOperation = "added" | "modified" | "removed";
export type RequirementKind = "openSpec" | "visualResult" | "outcome";

export interface Requirement {
  id: string;
  changeId: string;
  kind: RequirementKind;
  spec: string;
  operation: RequirementOperation;
  content: string;
  scenarios: string[];
  contentFingerprint: string;
}

export type SpecImpactKind = "added" | "modified";

export interface SpecImpact {
  key: string;
  title: string;
  kind: SpecImpactKind;
}

export interface FrozenDefinition {
  revision: number;
  destinationRef: string;
  destinationHead: string;
  semanticFingerprint: string;
  specKeys: string[];
  requirementKeys: string[];
  principleKeys: string[];
}

export type PreflightBlocker = "notFrozen" | "noAttempt" | "worktreeMissing" | "destinationAdvanced";

export interface ExecutionPreflight {
  projectId: string;
  changeId: string;
  revision: number;
  stage: ChangeStage;
  eligible: boolean;
  blockers: PreflightBlocker[];
  attemptId: string | null;
  worktreePath: string | null;
}

export type AcceptPreflightBlocker =
  | "acceptanceBasisChanged"
  | "acceptInProgress"
  | "reviewNotApplicable"
  | "runtimeInconsistent"
  | "notReady"
  | "noFrozenDefinition"
  | "noAttempt"
  | "attemptNotBound"
  | "candidateBasisMissing"
  | "candidateNotSealed"
  | "worktreeMissing"
  | "worktreeConflict"
  | "destinationAdvanced"
  | "destinationNotCheckedOut"
  | "destinationDirty"
  | "destinationConflict"
  | "openSpecUnavailable"
  | "openSpecInvalid"
  | "writerBusy";

export interface AcceptPreparation {
  projectId: string;
  changeId: string;
  revision: number;
  acceptanceBasis: string;
  preparationId: string | null;
  destinationRef: string;
  destinationHead: string;
  currentSpecPaths: string[];
  conflicts: string[];
}

export interface AcceptExecution {
  executionId: string;
  stopFailure: unknown | null;
  projectId: string;
  changeId: string;
  commandId: string;
  step: AcceptStep | null;
  stopping: boolean;
}

export interface AcceptPreflight {
  finalCommitMessage: string | null;
  checks: CheckItem[];
  writerHolder: string | null;
  openspecValidation: { name: string; valid: boolean; issues: { level: string; path: string; message: string }[]; cliVersion: string | null } | null;
  basisChanges: { currentSpecPaths: string[] } | null;
  operation: "accept" | "recover";
  acceptanceBasis: string | null;
  projectId: string;
  changeId: string;
  revision: number;
  eligible: boolean;
  blockers: AcceptPreflightBlocker[];
  attemptId: string | null;
  candidateBasis: string | null;
  destinationRef: string | null;
  destinationObservation: GitObservation | null;
  worktreeObservation: ManagedWorktreeObservation | null;
  openspec: OpenSpecRuntimeStatus;
}

export type AcceptStep = "archiveOpenSpec" | "commitWorktree" | "fastForwardDestination" | "cleanupWorktree" | "stopChangeSessions";
export type AcceptStepState = "pending" | "active" | "completed" | "skipped" | "failed";

export interface AcceptStepProgress {
  step: AcceptStep;
  state: AcceptStepState;
  receiptId: string | null;
  result: string | null;
  error: string | null;
  diagnostic?: unknown;
}

export type AcceptClosingState = "notClosing" | "observing" | "awaitingDecision" | "failed" | "closed";

export type AcceptClosingPhase = "protocolNotification" | "childReap" | "resourceVerification" | "outputDrain" | "recordCommit" | "ownershipUnknown";

export interface AcceptClosingRemaining {
  sessionId: string;
  instanceId: string;
  observationId: string;
  phase: AcceptClosingPhase;
  reason: string;
  diagnostic?: unknown;
}

export interface AcceptClosing {
  remaining: AcceptClosingRemaining[];
  observedAtMs: number;
}

export type AcceptExecutionSource = { kind: "human" } | { kind: "delegated"; authorizationId: string; policy: string; grantedAtMs: number; taskId: string; operationId: string };

export interface AcceptProgress {
  presentedBasis?: { executionSource?: AcceptExecutionSource | null } | null;
  projectId: string;
  changeId: string;
  revision: number;
  commandId: string;
  failed: boolean;
  done: boolean;
  failure: string | null;
  closing?: AcceptClosing | null;
  steps: AcceptStepProgress[];
}

export type AttemptState = "Allocating" | "Bound" | "Failed" | "Retired";

export interface Attempt {
  id: string;
  projectId: string;
  changeId: string;
  targetRef: string;
  workspaceId: string | null;
  state: AttemptState;
}

export type EffectReceiptState = "Prepared" | "Settled" | "Failed";

export interface EffectReceipt {
  id: string;
  projectId: string;
  description: string;
  state: EffectReceiptState;
  result: string | null;
}

export type ChangeSummary = Omit<Change, "description" | "requirements" | "specImpacts" | "definitionDocuments"> & { hasDescription?: boolean };

export type BoardChange = Pick<ChangeSummary, "id" | "projectId" | "title" | "stage" | "revision" | "createdAtMs" | "stageEnteredAtMs" | "hasDescription"> & { hasCurrentDefinition?: boolean; candidateBasis?: string | null; reviewRevision?: number };
