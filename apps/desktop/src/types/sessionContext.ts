import type { Attempt, Change, ChangeStage } from "./change.ts";
import type { CandidateRecord } from "./candidate.ts";
import type { EvidenceBinding, EvidenceRecord } from "./evidence.ts";
import type { AgentTurnStatus, SessionSpace, SessionStatus, SessionSubject } from "./session.ts";
import type { GuideRecord } from "./guide.ts";
import type { ChangeRuntimeIntegrity, ChangeRuntimeState } from "./projection.ts";

export interface LifecycleStageDefinition { stage: ChangeStage; task: string }
export interface ContextDocument { kind: string; key: string; path: string; content: string }
export interface PeerSessionContext {
  sessionId: string;
  title: string | null;
  status: SessionStatus;
  activeTurn: boolean;
  latestTurnStatus: AgentTurnStatus | null;
  lastActivityMs: number | null;
  eventCount: number;
}
export interface SessionContextEnvelope {
  schemaVersion: 1;
  outputLocale: "zh-CN" | "en-US";
  lifecycle: LifecycleStageDefinition[];
  currentStage: ChangeStage | null;
  currentTask: string;
  sessionSpace: SessionSpace;
  subject: SessionSubject | null;
  projectId: string;
  workspace: string;

  peerSessions: PeerSessionContext[];
  peerSessionsOmitted: number;
  change: Change | null;
  attempt: Attempt | null;
  changeIntegrity?: ChangeRuntimeIntegrity | null;
  changeState?: ChangeRuntimeState | null;
  semanticDocuments: ContextDocument[];
  evidence: EvidenceRecord[];
  evidenceBindings: EvidenceBinding[];
  candidates: CandidateRecord[];
  acceptedGuide: GuideRecord[];
  guideImpacts: Array<{
    changeId: string;
    requirementId: string;
    guideId: string;
    guideRevision: number;
    disposition: "created" | "updated" | "used" | "deleted";
    snapshot: GuideRecord;
  }>;
}
