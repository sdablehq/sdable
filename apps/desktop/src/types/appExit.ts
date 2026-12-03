import type { AppResponse } from "./errors.ts";
import type { ActionStep } from "./action.ts";

export interface AppExitRequest {
  requestId: string;
  revision: number;
  steps: ActionStep[];
  agentTurnCount: number;
  processCount: number;
  previewCount: number;
  projectCount: number;
  blockers: AppExitBlocker[];
  failures: string[];
  notices: string[];
  diagnostics?: AppResponse[];
  phase: "waitingForPreparation" | "stoppingWork" | "disconnectingAgents" | "finishing" | "awaitingDecision" | "forcing" | "failed";
  closeStage?: "running" | "quiescing" | "closing" | "terminated";
  closeIntent?: "exit" | "update";
}

export interface AppExitBlocker {
  kind: "session" | "execution" | "preview" | "process";
  title: string;
  context: string | null;
}

export interface AppExitResult {
  stoppedProjectCount: number;
  failures: string[];
  notices: string[];
  diagnostics?: AppResponse[];
}
