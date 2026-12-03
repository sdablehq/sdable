import type { Server } from "node:http";
import type { CatalogRepository } from "../catalog/types.ts";
import type { RunSelectionInput } from "../runner/selection.ts";
import type { ExecutionOptions, RunOutcome, ResultStatus } from "../runner/types.ts";
import type { ReportEvent, ReportRun } from "../reporters/types.ts";
import type { ScenarioRow } from "../scenarios/types.ts";
import type { createMaintenanceService } from "../maintenance/service.ts";

export interface ReportStatus {
  status: string; generatedAt?: string; generator?: string; runId?: string;
  reportPath?: string | undefined; url?: string | null; limitations?: string[]; error?: string;
  counts?: Record<string, number>;
}
export interface RunRead { summary: ReportRun; events: ReportEvent[]; reportStatus: ReportStatus | null }
export interface RunListEntry extends Partial<Pick<ReportRun, "planId" | "startedAt" | "endedAt" | "outcome" | "state" | "total" | "completed">> { runId: string; readError?: string }
export interface WorkbenchRunHandle { runId: string; completion: Promise<unknown>; cancel(): unknown }
export type WorkbenchRunInput = RunSelectionInput & { root: string; options: ExecutionOptions; report: boolean };
export type MaintenanceService = Awaited<ReturnType<typeof createMaintenanceService>>;
export interface WorkbenchMaintenance {
  preview(): unknown; list(): unknown; read(id: string): unknown;
  start(input: unknown): Promise<{ id: string }>;
  cancel(id: string): unknown; shutdown(): Promise<void>;
}
export interface WorkbenchOptions {
  root?: string; port?: number; fixture?: boolean; repository?: CatalogRepository;
  startRun?: (input: WorkbenchRunInput) => Promise<WorkbenchRunHandle>;
  generateReport?: (directory: string) => Promise<string | null>;
  maintenanceService?: WorkbenchMaintenance | Promise<WorkbenchMaintenance>;
}
export type WorkbenchServer = Server & { shutdown(): Promise<void> };
export interface ScenarioEvidence {
  status: ResultStatus | "unverified" | "stale"; granularity: "definition"; reason: string;
  runId?: string; startedAt?: string; outcome?: RunOutcome;
}
export type ScenarioEvidenceRow = ScenarioRow & { evidence: ScenarioEvidence };
