import { useEffect, useRef } from "react";
import type { ProjectActionScope } from "./projectActionScope";
type Kind = "draft" | "creation" | "principle" | "registry" | "removal" | "selection" | "deletion";
function identity(scope: ProjectActionScope, kind: Kind): string {
  const project = scope.selectedProject?.id ?? null;
  const change = [scope.selectedChange?.id, scope.selectedChange?.revision];
  switch (kind) {
    case "draft": return JSON.stringify([project, change, scope.draftEditSection, scope.newChangeTitle, scope.newChangeDescription, scope.newChangeDestinationRef, scope.newChangeSpecKeys, scope.newChangePrincipleKeys]);
    case "creation": return JSON.stringify([project, change, scope.changeCreationDraft, scope.targetRef]);
    case "principle": return JSON.stringify([project, scope.principleEditorKey, scope.principleEditField, scope.principleTitleDraft, scope.principleContentDraft, scope.principleApplicationDraft, scope.principleScopeDraft]);
    case "registry": return JSON.stringify([project, scope.pendingPath, scope.pendingRebindProjectId]);
    case "removal": return JSON.stringify([project, scope.removalProject?.id]);
    case "selection": return JSON.stringify([project, change]);
    case "deletion": return JSON.stringify([project, change, scope.changeDeleteConfirmation?.change.id, scope.changeDeleteConfirmation?.change.revision]);
  }
}
export function useProjectEditIdentity(scope: ProjectActionScope) {
  const latest = useRef(scope);
  latest.current = scope;
  const active = useRef(true);
  const epochs = useRef<Record<string, number>>({});
  useEffect(() => { active.current = true; return () => { active.current = false; }; }, []);
  return {
    latest,
    advance(kind: Kind) { epochs.current[kind] = (epochs.current[kind] ?? 0) + 1; },
    capture(kind: Kind, targetChange?: { id: string; revision: number }) {
      const original = kind === "selection" && targetChange
        ? JSON.stringify([scope.selectedProject?.id ?? null, [targetChange.id, targetChange.revision]]) : identity(scope, kind);
      const epoch = epochs.current[kind] ?? 0;
      const projectId = scope.selectedProject?.id ?? null;
      return () => active.current && latest.current.selectedProjectIdRef.current === projectId
        && epoch === (epochs.current[kind] ?? 0) && identity(latest.current, kind) === original;
    },
  };
}
export type ProjectEditIdentity = ReturnType<typeof useProjectEditIdentity>;
