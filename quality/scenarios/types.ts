export interface ScenarioText { requirementText: string; scenarioText: string }
export type ChangeStatus = "added" | "modified" | "removed" | "unchanged";
export interface ScenarioRow {
  id: string; address: string; capability: string; requirement: string; scenario: string;
  current: ScenarioText | null; before: ScenarioText | null; changeStatus: ChangeStatus;
  definitionIds: string[]; hasTests: boolean; executable: boolean; needsMaintenance: boolean;
  tags: string[]; suggestedRenameId?: string;
}
export interface ScenarioCounts {
  total: number; withTests: number; executable: number; needsMaintenance: number;
  complete: number; missingTests: number; byStatus: Record<ChangeStatus, number>;
}
