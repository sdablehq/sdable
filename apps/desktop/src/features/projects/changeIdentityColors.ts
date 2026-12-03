import type { CSSProperties } from "react";
import type { ChangeSummary } from "../../types/change";
import { changeBelongsInSessionRail } from "./sessionRailPresentation.ts";

const COMMON_COLOR_SLOTS = [0, 1, 2, 3, 4, 5, 12, 13, 14, 15, 16, 17] as const;
const SECONDARY_COLOR_SLOTS = [6, 7, 8, 9, 10, 11, 18, 19, 20, 21, 22, 23, 24, 25, 26, 27, 28, 29, 30, 31] as const;
const COLOR_PRIORITY = [...COMMON_COLOR_SLOTS, ...SECONDARY_COLOR_SLOTS] as const;
export const COMMON_CHANGE_IDENTITY_COLORS = COMMON_COLOR_SLOTS.length;
export const SECONDARY_CHANGE_IDENTITY_COLORS = SECONDARY_COLOR_SLOTS.length;
export const CHANGE_IDENTITY_COLOR_COUNT = COMMON_CHANGE_IDENTITY_COLORS + SECONDARY_CHANGE_IDENTITY_COLORS;

export type ChangeIdentityColors = Record<string, number>;

function validColor(color: number | undefined): color is number {
  return typeof color === "number" && Number.isInteger(color) && color >= 0 && color < CHANGE_IDENTITY_COLOR_COUNT;
}

export function assignChangeIdentityColors(previous: ChangeIdentityColors, changes: readonly Pick<ChangeSummary, "id" | "createdAtMs" | "stage">[]): ChangeIdentityColors {
  const active = changes.filter(changeBelongsInSessionRail).sort((left, right) =>
    (left.createdAtMs ?? 0) - (right.createdAtMs ?? 0) || left.id.localeCompare(right.id)
  );
  const next: ChangeIdentityColors = {};
  const uses = Array<number>(CHANGE_IDENTITY_COLOR_COUNT).fill(0);
  for (const color of Object.values(previous)) if (validColor(color)) uses[color] = (uses[color] ?? 0) + 1;
  for (const change of active) {
    const color = previous[change.id];
    if (validColor(color)) next[change.id] = color;
  }
  for (const change of active) {
    if (next[change.id] !== undefined) continue;
    let color = COLOR_PRIORITY.find((slot) => uses[slot] === 0);
    if (color === undefined) color = COLOR_PRIORITY.find((slot) => uses[slot] === Math.min(...uses)) ?? COLOR_PRIORITY[0];
    next[change.id] = color;
    uses[color] = (uses[color] ?? 0) + 1;
  }
  return next;
}

export function recordChangeIdentityColors(previous: ChangeIdentityColors, changes: readonly Pick<ChangeSummary, "id" | "createdAtMs" | "stage">[]): ChangeIdentityColors {
  const retained = { ...previous };
  for (const change of changes) {
    if (!changeBelongsInSessionRail(change)) delete retained[change.id];
  }
  return { ...retained, ...assignChangeIdentityColors(retained, changes) };
}

const keyFor = (projectId: string) => `sdable:change-identity-colors:${projectId}`;

export function readChangeIdentityColors(projectId: string): ChangeIdentityColors {
  try {
    const raw = localStorage.getItem(keyFor(projectId));
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    return Object.fromEntries(Object.entries(parsed).filter((entry): entry is [string, number] =>
      Number.isInteger(entry[1]) && (entry[1] as number) >= 0 && (entry[1] as number) < CHANGE_IDENTITY_COLOR_COUNT
    ));
  } catch {
    return {};
  }
}

export function saveChangeIdentityColors(projectId: string, colors: ChangeIdentityColors) {
  try {
    localStorage.setItem(keyFor(projectId), JSON.stringify(colors));
  } catch {
  }
}

export function changeIdentityStyle(color: number | undefined): CSSProperties | undefined {
  return color === undefined ? undefined : { "--change-identity-color": `var(--color-change-identity-${color})` } as CSSProperties;
}
