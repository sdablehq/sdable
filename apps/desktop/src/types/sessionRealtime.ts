import type { AgentInteractionRequest, PermissionAttention } from "./agentInteraction";
import type { AgentConnectionState } from "./session";
import type { SessionMessageQueue } from "../lib/desktop";

export type SteeringAvailability = { supported: boolean; available: boolean; observation?: number };

export type SessionRealtimeKind = "queue" | "interaction" | "permission" | "steering" | "connection" | "definition" | "activity";

export type SessionActivityRow = { sessionId: string; active: boolean };

export type DefinitionMaterialPublication = {
  sessionRevision: number;
  changeRevision: number;
  cause: "projectPlanBound" | "projectPlanChanged" | "revisionRegistration" | "revisionProjection"
    | "saveAdmission" | "saveResult" | "materialization"
    | "planPreparation" | "planGeneration";
  materialRef: string | null;
  planVersionSequence?: number;
};

export type SessionRealtimeEvent = {
  epoch: string;
  sequence: number;
  kind: SessionRealtimeKind;
  projectId: string;
  sessionId: string | null;
  changeId: string | null;
  entityId: string | null;
  payload: unknown;
};

export type SessionRealtimeQueueSnapshot = {
  sessionId: string;
  queue: SessionMessageQueue;
  steering: SteeringAvailability;
  retryTurnId: string | null;
};

export type SessionRealtimeSnapshot = {
  epoch: string;
  sequence: number;
  sessionId: string | null;
  changeId: string | null;
  queues: SessionRealtimeQueueSnapshot[];
  interactions: AgentInteractionRequest[];
  permissionAttention: PermissionAttention[];
  connectionStates: Record<string, AgentConnectionState>;
  definition?: { sessionRevision: number; changeRevision: number };
  activity?: SessionActivityRow[];
};
