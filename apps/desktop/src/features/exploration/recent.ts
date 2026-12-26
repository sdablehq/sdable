export type Destination = "conversation" | "experiment" | "change" | "artifact" | "space";
export type Visit = { kind: Destination; id: string; at: number };
const key = (project: string) => "sdable:work-visits:" + project;
const kinds = new Set(["experiment", "change", "artifact", "space"]);

// Only object identities live here. Titles, status and even the existence of an
// object are resolved from the current project each time the list is displayed.
export function visits(project: string): Visit[] {
  try {
    const value: unknown = JSON.parse(localStorage.getItem(key(project)) ?? "[]");
    return Array.isArray(value)
      ? value.filter((v) => v && kinds.has(v.kind) && typeof v.id === "string" && Number.isFinite(v.at)).slice(0, 100)
      : [];
  } catch {
    return [];
  }
}

export function visit(project: string, kind: Destination, id: string) {
  if (!project || !id || !kinds.has(kind)) return;
  const next = visits(project).filter((v) => v.kind !== kind || v.id !== id);
  next.unshift({ kind, id, at: Date.now() });
  try {
    localStorage.setItem(key(project), JSON.stringify(next.slice(0, 100)));
  } catch {
    /* Optional local history. */
  }
}
