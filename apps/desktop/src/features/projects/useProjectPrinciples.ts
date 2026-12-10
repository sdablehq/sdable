import { useEffect, useState } from "react";
import { useStore } from "zustand";
import { createPrinciple, deletePrinciple, updatePrinciple } from "../../lib/desktop";
import type { PrincipleRecord } from "../../types/semantics";
import { runProjectTask } from "../../state/project/projectOperations";
import { refreshProjectCatalog } from "./projectActionReads";
import { publishProjectReceipt } from "./projectActionReceipts";
import type { ProjectActionScope } from "./projectActionScope";
import type { ProjectEditIdentity } from "./useProjectEditIdentity";
export function useProjectPrinciples(scope: ProjectActionScope, edits: ProjectEditIdentity) {
  const target = scope.projectScope;
  const tasks = useStore(target.store, data => data.operations.tasks);
  const [principleErrors, setPrincipleErrors] = useState<Record<string, unknown>>({});
  useEffect(() => { setPrincipleErrors({}); }, [scope.selectedProject?.id]);
  function clearPrincipleError(key: string) {
    setPrincipleErrors(current => {
      if (!(key in current)) return current;
      const next = { ...current };
      delete next[key];
      return next;
    });
  }
  function recordPrincipleError(key: string, error: unknown) {
    setPrincipleErrors(current => ({ ...current, [key]: error }));
  }
  function closePrincipleEditor() {
    edits.advance("principle");
    scope.setPrincipleEditorKey(null); scope.setPrincipleEditField(null);
    scope.setPrincipleTitleDraft(""); scope.setPrincipleContentDraft("");
    scope.setPrincipleScopeDraft("project"); scope.setPrincipleApplicationDraft("optional");
    scope.setDeletingPrincipleKey(null);
  }
  function openPrincipleEditor(key: string | null) {
    const principle = key ? scope.principles?.find(item => item.key === key) : null;
    if (key && !principle) return;
    edits.advance("principle");
    scope.setPrincipleEditorKey(key ?? "new"); scope.setPrincipleEditField(key ? null : "all");
    scope.setPrincipleTitleDraft(principle?.title ?? ""); scope.setPrincipleContentDraft(principle?.content ?? "");
    scope.setPrincipleScopeDraft("project"); scope.setPrincipleApplicationDraft(principle?.application ?? "optional");
    scope.setDeletingPrincipleKey(null);
  }
  function editPrincipleField(field: "title" | "content") {
    const principle = scope.principles?.find(item => item.key === scope.principleEditorKey);
    if (!principle) return;
    edits.advance("principle");
    scope.setPrincipleTitleDraft(principle.title); scope.setPrincipleContentDraft(principle.content); scope.setPrincipleEditField(field);
  }
  function cancelPrincipleEdit() {
    edits.advance("principle");
    if (scope.principleEditorKey === "new") closePrincipleEditor(); else scope.setPrincipleEditField(null);
  }
  async function savePrinciple() {
    const { selectedProject, principles, principleEditorKey: key, principleTitleDraft: title, principleContentDraft: content, principleScopeDraft: destination, principleApplicationDraft: application } = scope;
    if (!selectedProject || !principles || !key || !title.trim() || !content.trim()) return;
    const principle = principles.find(item => item.key === key);
    if (key !== "new" && !principle) return;
    const operation = `principle:${key}`;
    if (target.store.getState().operations.tasks[operation]?.pending) return;
    const matches = edits.capture("principle");
    clearPrincipleError(key);
    try {
      const saved = await runProjectTask(target, operation, async () => {
        const value = key === "new" ? await createPrinciple(target.projectId, destination, application, title, content)
          : await updatePrinciple(target.projectId, principle!.key, principle!.revision, principle!.scope.kind, application, title, content);
        publishProjectReceipt(target, operation, { kind: "principle", value }); return value;
      });
      if (matches()) {
        edits.advance("principle");
        scope.setPrincipleEditorKey(saved.key); scope.setPrincipleEditField(null);
        scope.setPrincipleTitleDraft(saved.title); scope.setPrincipleContentDraft(saved.content); scope.setPrincipleApplicationDraft(saved.application);
      }
      await refreshProjectCatalog(target, "principles");
    } catch (error) {
      recordPrincipleError(key, error);
    }
  }
  async function reclassifyPrinciple(principle: PrincipleRecord, destination: "global" | "project", application: "base" | "optional") {
    if (!scope.selectedProject) return;
    const operation = `principle:${principle.key}`;
    if (target.store.getState().operations.tasks[operation]?.pending) return;
    const matches = edits.capture("principle");
    clearPrincipleError(principle.key);
    try {
      const saved = await runProjectTask(target, operation, async () => {
        const value = await updatePrinciple(target.projectId, principle.key, principle.revision, destination, application, principle.title, principle.content);
        publishProjectReceipt(target, operation, { kind: "principle", value }); return value;
      });
      if (matches() && scope.principleEditorKey === principle.key) scope.setPrincipleApplicationDraft(saved.application);
      await refreshProjectCatalog(target, "principles");
    } catch (error) {
      recordPrincipleError(principle.key, error);
    }
  }
  async function removePrinciple(key: string) {
    const principle = scope.principles?.find(item => item.key === key);
    if (!scope.selectedProject || !principle) return;
    const operation = `principle:${key}`;
    if (target.store.getState().operations.tasks[operation]?.pending) return;
    const matches = edits.capture("principle");
    clearPrincipleError(key);
    try {
      await runProjectTask(target, operation, async () => {
        await deletePrinciple(target.projectId, principle.key, principle.revision);
        publishProjectReceipt(target, operation, { kind: "deleted" });
      });
      if (matches()) { scope.setDeletingPrincipleKey(null); if (scope.principleEditorKey === key) closePrincipleEditor(); }
      await refreshProjectCatalog(target, "principles");
    } catch (error) {
      recordPrincipleError(key, error);
    }
  }
  function openBehaviorPanel(panel: "specs" | "principles") {
    scope.setSelectedChangeId(null); scope.setChatSurface({ kind: "closed" }); scope.setWorkspaceView("board");
    closePrincipleEditor(); scope.navigatePage({ space: panel });
  }
  return { openBehaviorPanel, openPrincipleEditor, closePrincipleEditor, editPrincipleField, cancelPrincipleEdit, savePrinciple, reclassifyPrinciple, removePrinciple,
    principleErrors,
    isPrinciplePending: (key: string) => Boolean(tasks[`principle:${key}`]?.pending),
    savingPrinciple: Boolean(scope.principleEditorKey && tasks[`principle:${scope.principleEditorKey}`]?.pending),
  };
}
