export type ActionDomain = "system" | "project" | "session" | "change" | "preview" | "behavior" | "evidence" | "acceptance";
export type ActionActor = { kind: "human" } | { kind: "agent"; sessionId: string } | { kind: "hostRecovery" };
export type ActionKey = "defineChange" | "implementChange" | "verifyCandidate" | "approveAndRun" | "resumeChange" | "acceptChange" | "agentTurn" | "startPreview" | "stopPreview" | "previewCapture" | "integratePreview" | "admitEvidence" | "stopAll";
export type ActionStatus = "active" | "needsInput" | "completed" | "failed" | "cancelled";
export type ActionStepStatus = "pending" | "active" | "completed" | "skipped" | "failed";
export type ActionPresentation = "none" | "inline" | "dialog";
export type ActionExecutionScope =
  | { kind: "action"; actionId: string }
  | { kind: "session"; sessionId: string }
  | { kind: "command"; commandId: string };

export type ActionObject =
  | { kind: "project"; projectId: string }
  | { kind: "change"; projectId: string; changeId: string }
  | { kind: "session"; projectId: string; sessionId: string }
  | { kind: "attempt"; projectId: string; changeId: string; attemptId: string }
  | { kind: "unknown"; projectId: string };

export type ActionDecision = import("./projection.ts").CapabilityDecision | { status: "unknown"; reason: string };

export interface ActionApplicability {
  executionId: string;
  object: ActionObject;
  originalBasis: { attemptId: string | null; sourceCommandId: string | null; acceptCommandId: string | null; materialBasis: string | null; configurationBasis?: string | null; confirmationBasis: string | null };
  currentDecision: ActionDecision;
  continuationDecision: ActionDecision;
  responsibility: { status: "active" | "unresolved" | "settled" | "unknown"; reason: string };
}

export interface ActionObservation {
  actionExecution: ActionExecution;
  actionApplicability: ActionApplicability;
  observationRevision: number;
  currentReadDiagnostic: unknown | null;
}

export interface ActionStep {
  timeoutSeconds?: number;
  key: string;
  parentKey?: string;
  diagnostic?: { code: number; data: unknown; message: string };
  status: ActionStepStatus;
  detail?: string;
  dependsOn?: string[];
  label?: string;
  startedAtMs?: number;
  finishedAtMs?: number;
}

export interface ActionOutput {
  kind: string;
  label: string;
  path?: string;
}

export interface ActionNext {
  key: string;
  label: string;
  enabled: boolean;
}

export interface HumanBlocker {
  title: string;
  explanation: string;
  humanAction: string;
}

export interface ActionExecution {
  id: string;
  sourceCommandId?: string | null;
  projectId: string;
  changeId?: string;
  attemptId?: string;
  sessionId?: string;
  domain: ActionDomain;
  actor: ActionActor;
  kind: ActionKey;
  title: string;
  presentation: ActionPresentation;
  status: ActionStatus;
  startedAtMs: number;
  updatedAtMs: number;
  deadlineAtMs: number;
  objective?: string;
  trigger?: string;
  supersedesExecutionId?: string;
  materialBasis?: string;
  configurationBasis?: string;
  resultReason?: string;
  resultSourceTurnId: string | null;
  confirmationBasis?: string;
  steps: ActionStep[];
  outputs: ActionOutput[];
  blocker?: string;
  nextAction?: ActionNext;
  errorCode?: number;
  recoverable: boolean;
  resultSummary?: unknown;
  projectionRevision?: number;
  revision: number;
}
