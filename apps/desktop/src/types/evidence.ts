export type EvidenceKind = "text" | "code" | "terminal" | "image";
export type EvidenceSource = "hostObservation" | "humanAdmission" | "agentReport";

export interface EvidenceInput {
  kind: EvidenceKind;
  summary: string;
  content: string;
}

export interface EvidenceBindingInput { requirementKey: string; applicabilityRationale: string; limitations: string[]; }

export interface EvidenceRange { startLine: number; endLine: number }
export type EvidenceOrigin =
  | { type: "commitFile"; path: string; commit: string; range: EvidenceRange; requestedRange?: EvidenceRange }
  | { type: "worktreeFile"; path: string; fileHash: string; head?: string; range: EvidenceRange; requestedRange?: EvidenceRange }
  | { type: "terminalCapture"; captureId: string; range: EvidenceRange; requestedRange?: EvidenceRange };

export interface EvidenceRecord {
  id: string;
  projectId: string;
  changeId: string;
  attemptId: string;
  observerSession: string | null;
  source: EvidenceSource;
  sourceActionExecution?: string;
  kind: EvidenceKind;
  contentHash: string;
  summary: string | null;
  content: string;
  origin?: EvidenceOrigin;
}

export interface EvidenceBinding { id: string; evidenceId: string; requirementKey: string; applicabilityRationale: string; limitations: string[]; source: EvidenceSource; materialBasis: string; sourceActionExecution?: string; }
export interface EvidenceSubmissionResult { evidence: EvidenceRecord; bindings: EvidenceBinding[]; }
