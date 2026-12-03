import type { CleanupProgress, CleanupStep } from "../../types/cleanup";

export const cleanupSteps: readonly (CleanupStep | "finish")[] = [
  "sessionsStopped", "runtimeBindings", "workspace", "sessions", "materials", "finish",
];

export function deletionSteps(progress: CleanupProgress | null | undefined, status: "confirming" | "deleting" | "deleted" | "failed", remainingWorkspace = false, cleanupStatusUnknown = false) {
  const recorded = new Set<string>(progress?.completed);
  const pendingWorkspace = remainingWorkspace || Boolean(progress?.workspaceCleanup?.remainingFailure);
  const complete = (step: string) => step === "workspace" && (pendingWorkspace || cleanupStatusUnknown) ? false : status === "deleted" || recorded.has(step);
  const current = cleanupSteps.find(step => !complete(step) && !(pendingWorkspace && step === "workspace"));
  return cleanupSteps.map((step, index) => ({
    step,
    dependsOn: index === 0 ? [] : step === "sessions" ? ["runtimeBindings"] : [cleanupSteps[index - 1]!],
    status: pendingWorkspace && step === "workspace" ? "failed" : complete(step) ? "completed"
      : step !== current ? "pending"
      : (status === "failed" && progress) || (status === "confirming" && progress?.failure) ? "failed" : status === "deleting" ? "active" : "pending",
  } as const));
}

export function deletionProgressCopy(english: boolean) {
  return english ? {
    sessionsStopped: "Stop execution and conversations", runtimeBindings: "Release running resources",
    workspace: "Remove working directory", sessions: "Clear conversations", materials: "Clear unreferenced materials", finish: "Clear records and save result",
    completed: "Completed", active: "In progress", pending: "Pending", failed: "Stopped here",
  } : {
    sessionsStopped: "停止执行与会话", runtimeBindings: "释放运行资源", workspace: "移除工作目录",
    sessions: "清除会话内容", materials: "清除无引用材料", finish: "清除记录并保存结果", completed: "已完成", active: "进行中", pending: "待处理", failed: "停在此步",
  };
}
