import type { ChangeTimeRange } from "../../types/changeQuery";
export type BoardTimePreset = "today" | "7" | "30";
export type BoardTimeSelection = { start: string; end: string };

export function localDateTime(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function boardTimePreset(preset: BoardTimePreset): BoardTimeSelection {
  return { start: preset === "today" ? "now/d" : `now-${preset}d`, end: "now" };
}

export function isRelativeBoardTime(value: string): boolean {
  return ["now", "now/d", "now-7d", "now-30d"].includes(value);
}

export function boardTimeDate(value: string, now = new Date()): Date {
  if (isRelativeBoardTime(value)) {
    const date = new Date(now);
    if (value === "now/d") date.setHours(0, 0, 0, 0);
    else if (value !== "now") date.setDate(date.getDate() - Number(value.slice(4, -1)));
    if (!Number.isFinite(date.getTime()) || date.getTime() < 0) throw new Error("Invalid date");
    return date;
  }
  if (!/^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}(:\d{2})?$/.test(value)) throw new Error("Invalid date");
  const date = new Date(value);
  if (!Number.isFinite(date.getTime()) || date.getTime() < 0 || localDateTime(date).slice(0, value.length) !== value) throw new Error("Invalid date");
  return date;
}

export function boardTimeRange(selection: BoardTimeSelection, now = new Date()): ChangeTimeRange {
  const start = boardTimeDate(selection.start, now).getTime();
  const end = boardTimeDate(selection.end, now).getTime() + (selection.end === "now" ? 1 : 0);
  if (start >= end) throw new Error("Invalid range");
  return { stageEnteredFromMs: start, stageEnteredBeforeMs: end };
}
