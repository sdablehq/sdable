import type { ReactNode } from "react";
import type { StatusListStatus } from "./StatusList";
import type { Locale } from "../../i18n/locales";

export interface ProgressNode {
  id: string;
  title: string;
  status: StatusListStatus;
  statusLabel: string;
  summary?: string;
  timing?: { startedAtMs?: number | undefined; finishedAtMs?: number | undefined; observedAtMs?: number | undefined; recordedDurationMs?: number | undefined };
  detail?: ReactNode;
  diagnostic?: ReactNode;
  attention?: string;
  children?: readonly ProgressNode[];
  dependsOn?: readonly string[];
  relations?: "known" | "unknown";
  displayGroup?: boolean;
}

export function flattenProgress(nodes: readonly ProgressNode[]): ProgressNode[] {
  return nodes.flatMap(node => [node, ...flattenProgress(node.children ?? [])]);
}

export function progressActivity(node: ProgressNode) {
  const descendants = flattenProgress(node.children ?? []);
  const active = descendants.filter(child => child.status === "running" &&
    !flattenProgress(child.children ?? []).some(item => item.status === "running"));
  const failed = descendants.filter(child => child.status === "failed" &&
    !flattenProgress(child.children ?? []).some(item => item.status === "failed"));
  const waiting = descendants.filter(child => child.attention || child.status === "blocked" || child.status === "dependency-blocked");
  return { active, failed, waiting };
}

export function progressDefaultExpanded(node: ProgressNode) {
  const { active, failed, waiting } = progressActivity(node);
  return node.status === "running" || node.status === "failed" || Boolean(node.attention) ||
    active.length > 0 || failed.length > 0 || waiting.length > 0;
}

export function progressStatus(node: ProgressNode, blocked: ReadonlySet<string>, locale: Locale) {
  return node.status === "pending" && blocked.has(node.id)
    ? { status: "dependency-blocked" as const, statusLabel: locale === "zh-CN" ? "等待前置完成" : "Waiting for prerequisites" }
    : { status: node.status, statusLabel: node.statusLabel };
}
