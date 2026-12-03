import type { Locale } from "../../i18n/locales";
import type { EvidenceSource } from "../../types/evidence";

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
