export function projectDefinitionResult(result: DefinitionResult, run: RunDetail | null): DisplayResult {
  const summary = run?.summary;
  const terminal = summary?.endedAt || summary?.state === "finished" || (summary?.outcome && summary.outcome !== "running");
  if (terminal || result.status !== "incomplete" || result.reason !== "Queued") return result;

  if (!run?.activeHere) return { ...result, status: "unverified", reason: "活动状态未核实：此服务没有该 Run 的执行句柄", durationMs: null };

  const events = run.events ?? [];
  const started = events.findLast(event => event.type === "definition.started" && event.definitionId === result.definitionId);
  const finished = events.findLast(event => event.type === "definition.finished" && event.definitionId === result.definitionId);
  if (started && (!finished || Number.isInteger(started.sequence) && Number.isInteger(finished.sequence) && started.sequence > finished.sequence)) {
    return { ...result, status: "running", reason: "持久事件已记录开始，尚无结束事件", durationMs: null };
  }
  return { ...result, status: "pending", reason: "等待结果；最近事件不足以确认是否已开始", durationMs: null };
}

export function selectedRunSummary(run: RunDetail | null, selectedRunId: string | null) {
  return run?.summary?.runId === selectedRunId ? run.summary : null;
}
import type { DefinitionResult } from "../../runner/types.ts";
import type { RunDetail } from "./types.ts";

export type DisplayResult = Omit<DefinitionResult, "status" | "durationMs"> & {
  status: string; durationMs?: number | null; message?: string;
};
