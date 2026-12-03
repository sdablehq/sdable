import type { MaintenanceProjection } from "../../maintenance/contracts.ts";

const statusNames = { running: "维护中", completed: "本次已更新，待验证", failed: "维护失败", cancelled: "已取消", "timed-out": "已超时", interrupted: "任务中断" };

export function maintenanceRemaining(task: Pick<MaintenanceProjection, "scenarioIds" | "updatedScenarioIds"> | Partial<Pick<MaintenanceProjection, "scenarioIds" | "updatedScenarioIds">>) {
  return Math.max(0, (task.scenarioIds?.length ?? 0) - (task.updatedScenarioIds?.length ?? 0));
}

export function maintenanceStatusLabel(task: Pick<MaintenanceProjection, "status"> & Partial<Pick<MaintenanceProjection, "scenarioIds" | "updatedScenarioIds">>) {
  const updated = task.updatedScenarioIds?.length ?? 0;
  if (task.status === "completed" && maintenanceRemaining(task) > 0) return "部分更新，仍待维护";
  if (task.status !== "completed" && updated > 0 && task.status !== "running") return `部分更新后${statusNames[task.status] ?? task.status}`;
  return statusNames[task.status] ?? task.status;
}
