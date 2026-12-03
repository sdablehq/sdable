import type { Catalog } from "../../catalog/types.ts";
import type { MaintenanceDiagnostic, MaintenanceProjection } from "../../maintenance/contracts.ts";
import type { ExecutionOptions, RunPreview } from "../../runner/types.ts";
import type { ReportEvent, ReportRun } from "../../reporters/types.ts";
import type { WorkbenchScenarioRow } from "./scenario-view.ts";

export interface CatalogResponse { catalog: Catalog; revision: string; schema?: unknown }
export interface ScenarioResponse { rows: WorkbenchScenarioRow[]; catalogRevision: string }
export interface RunOptionsResponse {
  defaults: ExecutionOptions;
  capabilities: readonly ExecutionOptions["capabilities"][number][];
  limits: Record<"workers" | "cpu" | "memoryMb" | "providerSlots" | "providerCalls" | "timeoutMs" | "repeat", { min: number; max: number }>;
}
export interface MaintenancePreview {
  revision: string; specDigest: string; batches: string[][];
  pendingScenarioIds: string[]; maintainableScenarioIds: string[]; blocked: MaintenanceDiagnostic[];
}
export type { RunPreview };
export interface RunDetail {
  summary: ReportRun; events: ReportEvent[]; activeHere: boolean; cancelRequested?: boolean;
  reportStatus: { status: string; url?: string | null; error?: string } | null;
}
export interface RunListEntry extends Partial<Pick<ReportRun, "planId" | "startedAt" | "endedAt" | "outcome" | "state" | "total" | "completed">> {
  runId: string; selection?: string; readError?: string;
}
export interface RunListResponse { runs: RunListEntry[] }
export type MaintenanceJob = MaintenanceProjection | { id: string; status: "running" };
export interface MaintenanceListResponse { tasks: MaintenanceProjection[] }
export interface SourceResponse { path: string; text: string; truncated: boolean }
export interface MetaResponse { root: string; fixture: boolean }
