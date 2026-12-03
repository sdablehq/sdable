export type NotAdmitted = { kind: "notAdmitted"; reason: "applicationClosing" };
export function isNotAdmitted(value: unknown): value is NotAdmitted {
  if (!value || typeof value !== "object") return false;
  const record = value as Record<string, unknown>;
  return record.kind === "notAdmitted" && record.reason === "applicationClosing"
    && !("code" in record) && !("errorId" in record);
}
export function notAdmittedMessage(locale: string): string {
  return locale === "en-US" ? "The application is closing or installing an update. This operation was not executed."
    : "应用正在退出或安装更新，本次操作未执行。";
}

export type GitMaterialChange = { kind: "gitMaterialChanged"; detail?: string };
export function isGitMaterialChange(value: unknown): value is GitMaterialChange {
  if (!value || typeof value !== "object") return false;
  const record = value as Record<string, unknown>;
  return record.kind === "gitMaterialChanged"
    && (record.detail === undefined || typeof record.detail === "string")
    && !("code" in record) && !("errorId" in record);
}

export function gitMaterialChangeFromReceipt(summary: unknown): GitMaterialChange | null {
  if (!summary || typeof summary !== "object") return null;
  const record = summary as Record<string, unknown>;
  if (record.status !== "continue" || record.reason !== "basisChanged" || typeof record.detail !== "string") return null;
  return { kind: "gitMaterialChanged", detail: record.detail };
}

export function gitMaterialChangeMessage(locale: string): string {
  return locale === "zh-CN"
    ? "Git 材料已变化。请查看当前材料，再决定下一步。"
    : "Git material changed. Review the current material before deciding what to do next.";
}
