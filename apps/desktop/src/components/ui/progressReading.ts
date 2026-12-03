import type { ProgressNode } from "./progressNodes";

export interface ProgressReadingEntry {
  key: string;
  rootKey: string;
  node: ProgressNode;
  children: readonly ProgressReadingEntry[];
}

export function progressReading(nodes: readonly ProgressNode[]) {
  const occurrences = new Map<string, number>();
  const all: ProgressReadingEntry[] = [];
  const byKey = new Map<string, ProgressReadingEntry>();
  function read(node: ProgressNode, rootKey?: string): ProgressReadingEntry {
    const occurrence = occurrences.get(node.id) ?? 0;
    occurrences.set(node.id, occurrence + 1);
    const key = JSON.stringify([node.id, occurrence]);
    const entry: ProgressReadingEntry = { key, rootKey: rootKey ?? key, node, children: [] };
    all.push(entry);
    byKey.set(key, entry);
    entry.children = (node.children ?? []).map(child => read(child, entry.rootKey));
    return entry;
  }
  const roots = nodes.map(node => read(node));
  return { roots, all, byKey };
}
