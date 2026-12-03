import type { AppResponse } from "./errors.ts";

export type CleanupStep = "sessionsStopped" | "runtimeBindings" | "workspace" | "sessions" | "materials";
export interface CleanupProgress {
  projectId: string;
  changeId: string;
  expectedRevision: number;
  kind: "delete" | "remove";
  completed: CleanupStep[];
  failure: string | null;
  workspaceCleanup?: { remainingFailure?: AppResponse } | null;
  result?: CleanupResult | null;
}

export interface CleanupResult {
  projectId: string;
  changeId: string;
  revision: number;
  remainingWorkspaceFailure?: AppResponse;
  kind: "delete" | "remove";
}
