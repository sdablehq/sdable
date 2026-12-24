import { isChangeListPage } from "./projectPageRoute";
import type { ApplicationCommandError } from "../../lib/errors";
import type { ProjectWorkspaceView } from "../../types/project";
import { useCallback, useEffect, useRef, useState } from "react";

type ProjectEntryErrorScope = {
  changeId: string | null;
  workspaceView: ProjectWorkspaceView;
};

export function projectEntryErrorTarget(scope: ProjectEntryErrorScope): "change" | "project" {
  return scope.changeId && !isChangeListPage(scope.workspaceView) && scope.workspaceView !== "creation" ? "change" : "project";
}

export function useProjectEntryErrors(scope: ProjectEntryErrorScope) {
  const [error, setProjectError] = useState<string | ApplicationCommandError | null>(null);
  const [changeViewError, setChangeViewError] = useState<string | ApplicationCommandError | null>(null);
  const scopeRef = useRef(scope);
  scopeRef.current = scope;

  const setError = useCallback((next: string | ApplicationCommandError | null) => {
    if (next === null) {
      setProjectError(null);
      setChangeViewError(null);
    } else if (projectEntryErrorTarget(scopeRef.current) === "change") {
      setChangeViewError(next);
    } else {
      setProjectError(next);
    }
  }, []);

  useEffect(() => {
    setChangeViewError(null);
  }, [scope.changeId, scope.workspaceView]);

  return { error, changeViewError, setError };
}
