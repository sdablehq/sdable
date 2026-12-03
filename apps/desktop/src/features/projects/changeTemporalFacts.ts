import type { Change, ChangeStage } from "../../types/change";

export type ChangeTemporalFacts = Pick<Change, "stage" | "stageEnteredAtMs" | "stageEntryTimes">;

export function stageEntryTime(change: ChangeTemporalFacts, stage: ChangeStage): number | null {
  return (stage === change.stage ? change.stageEnteredAtMs : change.stageEntryTimes?.[stage]) ?? null;
}

export function formatChangeTime(value: number | null | undefined, mode: "board" | "cancelled" | "detail", now = Date.now()): { text: string; dateTime?: string } {
  if (value == null) return { text: "" };
  const date = new Date(value);
  if (!Number.isFinite(date.getTime())) return { text: "" };
  const pad = (part: number) => String(part).padStart(2, "0");
  const calendarDate = `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}`;
  const fullTime = `${calendarDate} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
  const dateTime = date.toISOString();
  if (mode === "detail") return { text: fullTime.slice(0, -3), dateTime };
  if (mode === "cancelled") return { text: fullTime, dateTime };
  const current = new Date(now);
  const days = Math.max(0, Math.round((
    Date.UTC(current.getFullYear(), current.getMonth(), current.getDate())
    - Date.UTC(date.getFullYear(), date.getMonth(), date.getDate())
  ) / 86_400_000));
  const text = days < 1
    ? `${pad(date.getHours())}:${pad(date.getMinutes())}`
    : days < 7
      ? `${days} ${days === 1 ? "day" : "days"} ago`
      : fullTime;
  return { text, dateTime };
}
