import type { ChangeExecutionRecovery, WorkspaceRecoveryConfirmation } from "../lib/executionRecovery";

type Operation = ChangeExecutionRecovery["operation"];
type Source = WorkspaceRecoveryConfirmation["source"];

export const executionRecoveryCopy = {
  "zh-CN": {
    title: (operation: Operation) => operation === "rework" ? "确认返工并恢复工作区" : "确认恢复工作区并运行",
    confirm: (operation: Operation) => operation === "rework" ? "返工、恢复并运行" : "恢复工作区并运行",
    path: "工作区路径",
    source: "恢复来源",
    sourceName: (source: Source) => source === "managedBranch" ? "原托管分支的提交" : "原批准执行的提交（后续进度不会恢复）",
    loss: "恢复限制：",
    approvalBoundary: "本次批准只适用于所展示的 Change、Attempt、Workspace 修订与精确恢复材料；若依据变化，必须重新读取并确认。",
    incomplete: "恢复资料不完整，请重新读取。",
    mismatch: "读取的 Change 或操作与当前请求不符，请重新读取。",
    steps: { workspaceUsers: "收束旧工作区使用者", workspaceRebuild: "重建托管工作区", workspaceCommit: "登记工作区修订" },
  },
  "en-US": {
    title: (operation: Operation) => operation === "rework" ? "Confirm rework and workspace recovery" : "Confirm workspace recovery and run",
    confirm: (operation: Operation) => operation === "rework" ? "Rework, recover and run" : "Recover workspace and run",
    path: "Workspace path",
    source: "Recovery source",
    sourceName: (source: Source) => source === "managedBranch" ? "Commit on the original managed branch" : "Original approved execution commit (later progress will not return)",
    loss: "Recovery limit:",
    approvalBoundary: "This approval applies only to the shown Change, Attempt, Workspace revision, and exact recovery material. Changes require a fresh read and approval.",
    incomplete: "Recovery material is incomplete. Read it again.",
    mismatch: "The returned Change or operation does not match this request. Read it again.",
    steps: { workspaceUsers: "Settle prior workspace users", workspaceRebuild: "Rebuild managed workspace", workspaceCommit: "Record workspace revision" },
  },
} as const;
