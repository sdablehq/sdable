import type { RuntimePresentation, ServiceRuntimeState, PreviewServiceState } from "../types/runtime";
import type { AcceptClosingPhase, AcceptStep, AcceptStepState } from "../types/change";

import type { AgentTurn } from "../types/session";

type Labels = readonly [string, string];
export const agentTurnStateLabels = {
  starting: ["正在启动", "Starting"], running: ["执行中", "Running"],
  cancelling: ["正在停止", "Stopping"], completed: ["已完成", "Completed"],
  failed: ["失败", "Failed"], interrupted: ["已中断", "Interrupted"],
} satisfies Record<AgentTurn["status"], Labels>;
export const serviceStateLabels = {
  pending: ["待启动", "Pending"], starting: ["正在启动", "Starting"],
  ready: ["可预览", "Ready"], failed: ["失败", "Failed"],
  stopping: ["正在停止", "Stopping"], stopped: ["已停止", "Stopped"], unknown: ["未知", "Unknown"],
} satisfies Record<ServiceRuntimeState, Labels>;
export const runtimePresentationLabels = {
  embeddedWeb: ["内嵌网页", "Embedded web view"],
  nativeWindow: ["原生窗口", "Native window"],
  deviceSurface: ["设备画面", "Device view"],
} satisfies Record<RuntimePresentation, Labels>;
export const processStateLabels = {
  created: ["已创建", "Created"], running: ["运行中", "Running"],
  exited: ["已退出", "Exited"], failed: ["失败", "Failed"], unknown: ["未知", "Unknown"],
} satisfies Record<PreviewServiceState, Labels>;
export const acceptStepLabels = {
  archiveOpenSpec: ["归档方案", "Archive plan"],
  commitWorktree: ["生成已接受 Change 的收束提交", "Create the accepted Change commit"],
  fastForwardDestination: ["快进目标分支", "Fast-forward the destination branch"],
  cleanupWorktree: ["清理托管工作区", "Clean up the managed worktree"],
  stopChangeSessions: ["关闭 Change 会话", "Close Change sessions"],
} satisfies Record<AcceptStep, Labels>;
export const acceptStepStateLabels = {
  pending: ["待执行", "Pending"], active: ["执行中", "In progress"],
  completed: ["已完成", "Completed"], skipped: ["已跳过", "Skipped"], failed: ["失败", "Failed"],
} satisfies Record<AcceptStepState, Labels>;

export const acceptClosingPhaseLabels = {
  protocolNotification: ["等待会话关闭通知", "Waiting for the session close notification"],
  childReap: ["等待会话进程退出", "Waiting for the session process to exit"],
  resourceVerification: ["核查会话资源是否释放", "Checking that session resources were released"],
  outputDrain: ["等待读取剩余输出", "Waiting for remaining output"],
  recordCommit: ["等待保存会话关闭结果", "Waiting for the session closure record to be saved"],
  ownershipUnknown: ["无法确认原会话连接", "The original session connection could not be verified"],
} satisfies Record<AcceptClosingPhase, Labels>;

export function enumLabel<K extends string>(labels: Record<K, Labels>, value: string, locale: "zh-CN" | "en-US", fallback = value): string {
  return Object.hasOwn(labels, value) ? labels[value as K][locale === "zh-CN" ? 0 : 1] : fallback;
}
