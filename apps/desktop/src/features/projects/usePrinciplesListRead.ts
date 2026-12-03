import { useEffect, useState } from "react";
import { useStore } from "zustand";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import type { ProjectStore } from "../../state/project/projectStore";
import { refreshProjectCatalog, resumeProjectCatalog, type ProjectCatalog } from "./projectActionReads";

type CatalogSurface = "list" | "selection" | null;

export function principleCatalogSurface(listVisible: boolean, selectionVisible: boolean): CatalogSurface {
  if (listVisible) return "list";
  return selectionVisible ? "selection" : null;
}

function useCatalogRead(scope: ProjectStore, surface: CatalogSurface, catalog: ProjectCatalog) {
  const [retry, setRetry] = useState(0);
  const task = useStore(scope.store, state => state.operations.tasks[`refresh:${catalog}`]);
  useEffect(() => {
    if (!surface) return;
    let active = true;
    const needed = () => active;
    const stop = subscribeReadAdmission(() => {
      if (ordinaryProjectionReadsPaused()) return;
      void resumeProjectCatalog(scope, catalog, needed).catch(() => {});
    });
    void refreshProjectCatalog(scope, catalog, needed).catch(() => {});
    return () => { active = false; stop(); };
  }, [scope, surface, retry, catalog]);
  return { pending: task?.pending ?? false, error: task?.error ?? null, retry: () => setRetry(value => value + 1) };
}

export function usePrinciplesListRead(scope: ProjectStore, surface: CatalogSurface) {
  return useCatalogRead(scope, surface, "principles");
}

export function useOpenSpecCatalogRead(scope: ProjectStore, visible: boolean) {
  return useCatalogRead(scope, visible ? "list" : null, "openSpec");
}
