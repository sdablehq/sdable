import { useCallback, useSyncExternalStore } from "react";
import { invoke } from "../../lib/desktopInvoke";
import { listen } from "../../lib/events";
import { reportError } from "../../lib/errorReporting";

type PreparedMarker = { changeId: string; marked: boolean; revision: number };
type MergedMarker = { changeId: string; commandId: string };
type CardMarker =
  | ({ kind: "prepared" } & PreparedMarker)
  | ({ kind: "merged" } & MergedMarker);
type MarkerKind = CardMarker["kind"];
type MarkerEvent = CardMarker & { projectId: string };
type Markers = { prepared: PreparedMarker[]; merged: MergedMarker[] };

type Snapshot = {
  marker: CardMarker | null | undefined;
  busy: boolean;
  error: unknown;
};
type Cell = { kind: MarkerKind; changeId: string; snapshot: Snapshot; listeners: Set<() => void> };
type Project = { cells: Map<string, Cell>; dispose: Promise<() => void>; reading: boolean };

const initial: Snapshot = { marker: undefined, busy: false, error: null };
const projects = new Map<string, Project>();

function markerKey(kind: MarkerKind, changeId: string) {
  return `${kind}:${changeId}`;
}

function publish(cell: Cell, patch: Partial<Snapshot>) {
  cell.snapshot = { ...cell.snapshot, ...patch };
  cell.listeners.forEach(listener => listener());
}

function applyMarker(project: Project, marker: CardMarker) {
  const cell = project.cells.get(markerKey(marker.kind, marker.changeId));
  if (!cell) return;
  const previous = cell.snapshot.marker;
  if (previous?.kind === "prepared" && marker.kind === "prepared" && previous.revision >= marker.revision) return;
  if (previous?.kind === "merged" && marker.kind === "merged" && previous.commandId === marker.commandId) return;
  publish(cell, { marker, error: null });
}

async function readPending(projectId: string, project: Project) {
  if (project.reading || projects.get(projectId) !== project) return;
  project.reading = true;
  try {
    await project.dispose;
    while (projects.get(projectId) === project) {
      const cells = [...project.cells.values()].filter(cell => cell.snapshot === initial).slice(0, 100);
      if (!cells.length) break;
      const ids = (kind: MarkerKind) => cells.filter(cell => cell.kind === kind).map(cell => cell.changeId);
      try {
        const result = await invoke<Markers>("get_managed_card_markers", {
          projectId, preparedIds: ids("prepared"), mergedIds: ids("merged"),
        });
        const prepared = new Map(result.prepared.map(marker => [marker.changeId, marker]));
        const merged = new Map(result.merged.map(marker => [marker.changeId, marker]));
        for (const cell of cells) {
          if (cell.snapshot !== initial) continue;
          if (cell.kind === "prepared") {
            const marker = prepared.get(cell.changeId);
            publish(cell, { marker: marker ? { kind: "prepared", ...marker } : null });
          } else {
            const marker = merged.get(cell.changeId);
            publish(cell, { marker: marker ? { kind: "merged", ...marker } : null });
          }
        }
      } catch (error) {
        for (const cell of cells) if (cell.snapshot === initial) publish(cell, { error });
      }
    }
  } finally {
    project.reading = false;
  }
}

function subscribe(projectId: string, kind: MarkerKind, changeId: string, listener: () => void) {
  let project = projects.get(projectId);
  if (!project) {
    const next: Project = {
      cells: new Map(),
      dispose: listen<MarkerEvent>("sdable-managed-card-marker", ({ payload }) => {
        if (payload.projectId === projectId) applyMarker(next, payload);
      }).catch(() => () => {}),
      reading: false,
    };
    projects.set(projectId, next);
    project = next;
  }
  const key = markerKey(kind, changeId);
  let cell = project.cells.get(key);
  if (!cell) {
    cell = { kind, changeId, snapshot: initial, listeners: new Set() };
    project.cells.set(key, cell);
    void readPending(projectId, project);
  }
  cell.listeners.add(listener);
  return () => {
    cell.listeners.delete(listener);
    if (!cell.listeners.size) project.cells.delete(key);
    if (!project.cells.size) {
      projects.delete(projectId);
      void project.dispose.then(dispose => dispose()).catch(reportError);
    }
  };
}

export function useCardMarker(projectId: string, kind: MarkerKind, changeId: string | null) {
  return useSyncExternalStore(
    useCallback(listener => changeId == null ? () => {} : subscribe(projectId, kind, changeId, listener), [projectId, kind, changeId]),
    useCallback(() => changeId == null ? initial : projects.get(projectId)?.cells.get(markerKey(kind, changeId))?.snapshot ?? initial, [projectId, kind, changeId]),
  );
}

export async function setPrepared(change: { projectId: string; id: string; revision: number }, marked: boolean) {
  const project = projects.get(change.projectId);
  const cell = project?.cells.get(markerKey("prepared", change.id));
  if (!project || !cell || cell.snapshot.busy || cell.snapshot.marker === undefined) return;
  const marker = cell.snapshot.marker;
  publish(cell, { busy: true, error: null });
  try {
    const committed = await invoke<PreparedMarker>("set_change_prepared", {
      projectId: change.projectId, changeId: change.id,
      expectedMarkerRevision: marker?.kind === "prepared" ? marker.revision : 0,
      marked, commandId: `prepared:${crypto.randomUUID()}`,
    });
    applyMarker(project, { kind: "prepared", ...committed });
  } catch (error) {
    publish(cell, { error });
  } finally {
    publish(cell, { busy: false });
  }
}
