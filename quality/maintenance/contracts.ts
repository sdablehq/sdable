export interface MaintenanceDiagnostic { scenarioId?: string; message: string }
export interface MaintenanceChange {
  scenarioId: string; action: "create" | "replace" | "remove"; id: string | null;
  previousSource: string[]; summary: string; source?: string;
}
export interface MaintenanceResult { revision: string; diff: string; definitions: MaintenanceChange[] }
export interface MaintenanceProjection {
  id: string; status: "running" | "completed" | "failed" | "cancelled" | "timed-out" | "interrupted";
  phase: "preparing" | "agent" | "validating" | "applying" | "cancelling" | "finished";
  summary: string; diagnostics: MaintenanceDiagnostic[];
  updatedScenarioIds: string[]; result: ({ diff: string } & Partial<MaintenanceResult>) | null;
  scenarioIds: string[]; model: string; createdAt: string; finishedAt: string | null;
}
