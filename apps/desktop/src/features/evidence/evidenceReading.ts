import type { Locale } from "../../i18n/locales";
import { shortCommit } from "../../lib/commitIdentity";
import type { EvidenceOrigin, EvidenceSource } from "../../types/evidence";

export function evidenceSummary(summary: string | null, locale: Locale): string {
  return summary ?? (locale === "zh-CN" ? "未记录作者摘要" : "No author summary recorded");
}

export function evidenceSourceLabel(source: EvidenceSource, locale: Locale): string {
  const labels = {
    hostObservation: ["系统观察", "System observation"],
    humanAdmission: ["Human 录入", "Human submission"],
    agentReport: ["Agent 报告", "Agent report"],
  };
  return labels[source][locale === "zh-CN" ? 0 : 1]!;
}

export function evidenceOriginLabel(origin: EvidenceOrigin, locale: Locale): string {
  const zh = locale === "zh-CN";
  const lines = `L${origin.range.startLine}–${origin.range.endLine}`;
  switch (origin.type) {
    case "commitFile":
      return zh ? `代码 · commit ${shortCommit(origin.commit)} · ${origin.path} · ${lines}` : `Code · commit ${shortCommit(origin.commit)} · ${origin.path} · ${lines}`;
    case "worktreeFile":
      return zh ? `代码 · 工作区 ${origin.path} · ${lines}` : `Code · worktree ${origin.path} · ${lines}`;
    case "terminalCapture":
      return zh ? `终端 · ${origin.captureId} · ${lines}` : `Terminal · ${origin.captureId} · ${lines}`;
  }
}
