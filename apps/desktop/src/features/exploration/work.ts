import { createContext, useContext, useEffect, useState } from "react";
import { readCatalog, type Catalog, type DirectionIndex, type Write, type RelatedChange } from "./data";
import { type Visit, visits, visit, type Destination } from "./recent";

export type Shelf =
  "guide" | "recent" | "pending" | "running" | "trials" | "artifacts" | "sky" | "profiles" | "all" | "archived";
export type WorkTarget = { shelf: Shelf; experiment?: string; version?: string; space?: string };
export type Work = {
  project: string;
  zh: boolean;
  index: DirectionIndex;
  catalog: Catalog;
  loading: boolean;
  error: boolean;
  retry: () => void;
  current: WorkTarget;
  spaceRead?: "pending" | "failed" | "ready";
  experimentNotice?: { session: string; experiment: string } | undefined;
  go: (target: WorkTarget) => void;
  open: (kind: Destination, id: string) => void;
  recent: Visit[];
  save: Write;
};
export function sessionExperiment(work: Work, session: string) {
  const notified = work.experimentNotice?.session === session ? work.experimentNotice.experiment : undefined;
  const active = work.catalog.experiments.filter(item => !item.finished);
  return active.find(item => item.id === notified)
    ?? active.find(item => item.source === session || item.workspace?.source === session);
}

export const ProjectWork = createContext<Work | undefined>(undefined);
export const useWork = () => useContext(ProjectWork);
export const emptyCatalog: Catalog = {
  experiments: [],
  conversations: [],
  changes: [],
  references: [],
  experimentSpaces: [],
  changeSpaces: [],
  experimentChanges: [],
};

export function useWorkCatalog(
  project: string,
  enabled: boolean,
  revision: number,
  page: WorkTarget,
  visible: boolean,
  conversation: string | undefined,
  change: string | null | undefined,
  go: Work["go"],
  chat: (id: string) => Promise<void>,
  detail: ((item: RelatedChange) => void) | undefined,
) {
  const [result, setResult] = useState<{ project: string; catalog: Catalog; error: boolean }>();
  const [recent, remember] = useState<{ project: string; items: Visit[] }>();
  const [navigationError, warn] = useState(false);
  const data = result?.project === project ? result : null;
  const catalog = data?.catalog ?? emptyCatalog;
  useEffect(() => {
    if (!enabled) return;
    let live = true;
    void readCatalog(project).then(
      (next) => {
        if (live && Array.isArray(next?.experiments))
          setResult({ project, catalog: { ...emptyCatalog, ...next }, error: false });
        else if (live) setResult({ project, catalog: emptyCatalog, error: true });
      },
      () => {
        if (live)
          setResult((before) => ({
            project,
            catalog: before?.project === project ? before.catalog : emptyCatalog,
            error: true,
          }));
      },
    );
    return () => {
      live = false;
    };
  }, [enabled, project, revision, visible, conversation, change]);
  // Track one deliberate destination. Repainting a parent or a background turn
  // never changes visit order. Dispatch sessions are filtered by the catalog.
  const kind: Destination | undefined = visible
    ? page.version
      ? "artifact"
      : page.experiment
        ? "experiment"
        : page.space
          ? "space"
          : undefined
    : conversation
      ? "conversation"
      : change
        ? "change"
        : undefined;
  const id = visible ? (page.version ?? page.experiment ?? page.space) : (conversation ?? change);
  useEffect(() => {
    if (!enabled) return;
    if (kind && id) visit(project, kind, id);
    remember({ project, items: visits(project) });
    warn(false);
  }, [enabled, project, kind, id]);
  function open(kind: Destination, id: string) {
    if (kind === "conversation") {
      void chat(id).catch(() => warn(true));
      return;
    }
    if (kind === "space") return go({ shelf: "sky", space: id });
    if (kind === "experiment") return go({ shelf: "trials", experiment: id });
    if (kind === "artifact") {
      const origin = catalog.experiments.find((e) => e.versions.some((v) => v.id === id));
      if (origin) go({ shelf: "artifacts", experiment: origin.id, version: id });
      return;
    }
    const item = catalog.changes.find((c) => c.id === id);
    if (item) detail?.(item);
  }
  return {
    catalog,
    recent: recent?.project === project ? recent.items : [],
    loading: !data && enabled,
    error: !!data?.error || navigationError,
    open,
  };
}
