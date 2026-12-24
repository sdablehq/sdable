import type { Original } from "../../types/change";

export function attachOriginal(value: Original[] | undefined, item: Original): Original[] {
  return value?.some((m) => m.version === item.version) ? value : [...(value ?? []), item];
}

export function detachOriginal(value: Original[], version: string): Original[] | undefined {
  const remaining = value.filter((m) => m.version !== version);
  return remaining.length ? remaining : undefined;
}
