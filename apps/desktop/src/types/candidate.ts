export interface CandidateRecord {
  id: string;
  projectId: string;
  changeId: string;
  attemptId: string;
  candidateBasis: string;
  materialFingerprint: string;
  gateConfigurationBasis?: string;
  requirementKeys: string[];
  evidenceIds: string[];
  sealed: boolean;
}

export interface CandidateGate {
  command: string[];
  configurationBasis: string;
}

export type CandidateGateOutcome = "succeeded" | "failed" | "interrupted";
export interface CandidateGateResult {
  projectId: string;
  changeId: string;
  attemptId: string;
  actionExecutionId: string;
  materialBasis: string;
  configurationBasis: string;
  outcome: CandidateGateOutcome;
  reason?: string;
}
