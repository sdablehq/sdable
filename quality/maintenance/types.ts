import type { MaintenanceChange, MaintenanceProjection } from "./contracts.ts";
export type { MaintenanceChange, MaintenanceDiagnostic, MaintenanceProjection, MaintenanceResult } from "./contracts.ts";
import type { Catalog, TestDefinition, CatalogRepository } from "../catalog/types.ts";
import type { ScenarioRecord } from "../spec-scenarios.ts";
import type { ScenarioRow } from "../scenarios/types.ts";
import type { MaintenanceProcess } from "./process.ts";
import type { Output } from "./output.generated.ts";

export type MaintenanceOutput = Output;
export type MaintenanceUpdate = Output["updates"][number];
export interface MaintenanceSourceContext { scenarioId: string; definition: TestDefinition; sources: { path: string; text: string }[] }
export interface SelectedScenario extends ScenarioRow { expectedDisposition: "create" | "replace" | "remove" }
export interface MaintenanceSelection {
  catalog: Catalog; revision: string; current: readonly ScenarioRecord[]; currentDigest: string;
  selected: SelectedScenario[]; context: MaintenanceSourceContext[][]; sourceDigests: Record<string, string>;
  basis: Catalog; expectedSpecDigest?: string;
}
export interface MaintenanceCandidate { catalog: Catalog; generated: { source: string; relative: string }[]; changes: MaintenanceChange[]; diff: string }
export interface MaintenanceState extends MaintenanceProjection {
  coordinatorPid: number; coordinatorStartedAt: string | null; agentProcess: MaintenanceProcess | null;
}
export interface MaintenanceHandle { id: string; completion: Promise<MaintenanceProjection>; cancel(): MaintenanceProjection }
export interface AgentInvocation {
  root: string; directory: string; prompt: string; model?: string; signal?: AbortSignal;
  onProgress?: (event: string) => unknown; onProcess?: (identity: MaintenanceProcess) => unknown;
  executable?: string;
}
export interface MaintenanceServiceOptions {
  root?: string; repository?: CatalogRepository;
  invokeAgent?: (input: AgentInvocation) => Promise<unknown>; taskRoot?: string; helperPath?: string;
  beforeStatusPublish?: (state: MaintenanceState) => void;
}
