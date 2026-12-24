import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { useRef, useState } from "react";
import { useStore } from "zustand";
import { addVisualResultRequirement, createChange, createDraftFromCancelledPlan, deleteChange, getChangeSummary, getDraftCreationCommand, readChangeDeleteImpact, removeChange, removeChangeRequirement, setChangeContextChanges, updateChangeDraft } from "../../lib/desktop";
import type { Change, ChangeSummary } from "../../types/change";
import type { DraftCreationCommand } from "../../types/session";
import { runProjectTask } from "../../state/project/projectOperations";
import { toAppResponseError } from "../../lib/errors";
import { capabilityIsAllowed } from "./changeLifecycle";
import { emptyChangeCreationDraft, updateChangeCreationDraft } from "./changeCreationDraft";
import { changeDetailReads } from "../../actions/sharedChangeDetailReads";
import { currentChangeDetail, emptyChangeDetail } from "../../actions/changeDetailReads";
import type { ChangeDeleteConfirmation, ProjectActionScope } from "./projectActionScope";
import type { ProjectEditIdentity } from "./useProjectEditIdentity";
import { publishProjectReceipt } from "./projectActionReceipts";
import { readServiceSelection, saveServiceSelection } from "../../state/project/serviceConfiguration";
import { beginActionRequest, closeAction, markActionResultKnown, updateDefinitionPresentation } from "../actions/actionPresentation";
import { forgetDraftCreation, markDraftCreationFailed, retainDraftCreation } from "./draftCreationOperation";

type FormCreationRequest = {
  delivery?: import("../../types/change").DeliveryDefinition | undefined;
  commandId: string;
  title: string;
  description: string;
  destinationRef: string | null;
  specKeys: string[];
  principleKeys: string[];
  contextChangeIds: string[];
  selectedServiceIds: string[];
  matches: () => boolean;
};

export function useProjectDraftEditors(scope: ProjectActionScope, edits: ProjectEditIdentity) {
  const workspace = useWorkspaceOwner();
  const { projectScope: target, selectedProject, selectedChange, locale } = scope;
  const tasks = useStore(target.store, data => data.operations.tasks);
  const draftFromPlanCommands = useRef(new Map<string, string>());
  const pendingFormCommand = useRef<{ signature: string; commandId: string } | null>(null);
  const [branchConfirmation, setBranchConfirmation] = useState<{ projectId: string; changeId: string; revision: number; from: string | null; to: string | null } | null>(null);
  function editable(change: Change) {
    return selectedProject?.id === change.projectId && capabilityIsAllowed(scope.changeRuntimeById[change.id]?.capabilities.editDraft ?? { status: "notApplicable" });
  }
  function closeDraftSectionEditor() {
    edits.advance("draft");
    scope.setDraftEditSection(null);
    scope.setNewChangeTitle(""); scope.setNewChangeDescription(""); scope.setNewChangeDestinationRef("");
    scope.setNewChangeSpecKeys([]); scope.setNewChangePrincipleKeys([]);
    setBranchConfirmation(null);
  }
  function resetChangeEditor() {
    edits.advance("creation");
    scope.setWorkspaceView(view => view === "creation" ? "board" : view);
    scope.resetChangeCreationDraft();
    closeDraftSectionEditor();
  }
  function openNewChangeEditor() {
    edits.advance("creation");
    scope.setSelectedChangeId(null); scope.setDraftEditSection(null); scope.setWorkspaceView("creation");
  }
  function openChangeProposal(title: string, specKeys: string[] = [], principleKeys: string[] = []) {
    scope.replaceChangeCreationDraft(updateChangeCreationDraft(emptyChangeCreationDraft(), { title, specKeys, principleKeys }));
    openNewChangeEditor();
  }
  function openDraftSectionEditor(change: Change, section: NonNullable<ProjectActionScope["draftEditSection"]>) {
    if (!editable(change)) return;
    edits.advance("draft"); setBranchConfirmation(null);
    scope.setNewChangeTitle(change.title); scope.setNewChangeDescription(change.description);
    scope.setNewChangeDestinationRef(change.destinationRef ?? "");
    scope.setNewChangeSpecKeys([...change.specKeys]); scope.setNewChangePrincipleKeys([...change.principleKeys]);
    scope.setDraftEditSection(section);
  }
  async function writeDraft(change: Change, execute: () => Promise<Change>, accepted?: (saved: Change) => void) {
    const key = `draft:${change.id}`;
    if (!editable(change) || target.store.getState().operations.tasks[key]?.pending) return;
    try {
      const saved = await runProjectTask(target, key, async () => {
        const value = await execute(); publishProjectReceipt(target, key, { kind: "change", value }); return value;
      });
      accepted?.(saved);
      if (target.hasChangeDemand(saved.id)) await changeDetailReads.read(target, saved.id, saved.revision, 0);
    } catch {  }
  }
  async function saveDraftSection(confirmedBranch = false) {
    if (!selectedChange || !selectedProject || !scope.newChangeTitle.trim() || !editable(selectedChange)) return;
    if (target.store.getState().operations.tasks[`draft:${selectedChange.id}`]?.pending) return;
    const destination = scope.newChangeDestinationRef.trim() || null;
    if (scope.draftEditSection === "targetRef") {
      if (destination === selectedChange.destinationRef) { closeDraftSectionEditor(); return; }
      if (!confirmedBranch) {
        setBranchConfirmation({ projectId: target.projectId, changeId: selectedChange.id, revision: selectedChange.revision, from: selectedChange.destinationRef, to: destination }); return;
      }
      if (!branchConfirmation || branchConfirmation.projectId !== target.projectId || branchConfirmation.changeId !== selectedChange.id || branchConfirmation.revision !== selectedChange.revision || branchConfirmation.to !== destination) { setBranchConfirmation(null); return; }
    } else if (confirmedBranch) { setBranchConfirmation(null); return; }
    const matches = edits.capture("draft");
    const title = scope.newChangeTitle.trim(), description = scope.newChangeDescription.trim();
    const specs = [...scope.newChangeSpecKeys], principles = [...scope.newChangePrincipleKeys];
    await writeDraft(selectedChange, () => updateChangeDraft(target.projectId, selectedChange.id, selectedChange.revision,
      title, locale, description, specs, principles, destination),
    () => { if (matches()) closeDraftSectionEditor(); });
    if (matches()) setBranchConfirmation(null);
  }
  async function saveDraftDelivery(change:Change, delivery:import("../../types/change").DeliveryDefinition, done:()=>void) {
    const description = change.description.trim() || delivery.plan;
    await writeDraft(change,()=>updateChangeDraft(target.projectId,change.id,change.revision,change.title,locale,
      description,[...change.specKeys],[...change.principleKeys],change.destinationRef,delivery),done);
  }
  async function saveDraftPrincipleKeys(change: Change, principleKeys: string[]) {
    const keys = [...principleKeys];
    await writeDraft(change, () => updateChangeDraft(target.projectId, change.id, change.revision, change.title, locale, change.description, [...change.specKeys], keys, change.destinationRef));
  }
  async function addDraftVisualResult(change: Change, content: string, accepted?: (saved: Change) => void) {
    await writeDraft(change, () => addVisualResultRequirement(target.projectId, change.id, content, change.revision, locale), accepted);
  }
  async function removeDraftRequirement(change: Change, requirementId: string) {
    await writeDraft(change, () => removeChangeRequirement(target.projectId, change.id, requirementId, change.revision, locale));
  }
  async function saveContextChanges(change: Change, contextChangeIds: string[]) {
    if (!selectedProject || change.projectId !== target.projectId) return;
    const key = `draft:${change.id}`, ids = [...contextChangeIds];
    if (target.store.getState().operations.tasks[key]?.pending) return;
    const saved = await runProjectTask(target, key, async () => {
      const value = await setChangeContextChanges(target.projectId, change.id, ids, change.revision, locale);
      publishProjectReceipt(target, key, { kind: "change", value });
      return value;
    });
    if (target.hasChangeDemand(saved.id)) await changeDetailReads.read(target, saved.id, saved.revision, 0);
  }
  async function saveServices(changeId: string, request: FormCreationRequest) {
    try {
      await runProjectTask(target, `creationServices:${changeId}`, async () => {
        await readServiceSelection(target, changeId, true);
        const selection = target.store.getState().configuration.selections[changeId];
        if (selection?.error) throw selection.error;
        await saveServiceSelection(target, changeId, [...request.selectedServiceIds], selection?.value?.revision ?? 0);
      });
    } catch (error) {
      updateDefinitionPresentation(target.projectId, request.commandId, { kind: "draftCreation", source: "form", busy: false, readOnOpen: true, error });
      markActionResultKnown(target.projectId, request.commandId);
      return;
    }
    markActionResultKnown(target.projectId, request.commandId);
    closeAction(target.projectId, request.commandId);
    forgetDraftCreation(target.projectId, request.commandId);
    pendingFormCommand.current = null;
  }

  async function runFormCreation(request: FormCreationRequest) {
    let saved: Change;
    try {
      saved = await runProjectTask(target, "create", async () => {
        const value = await createChange(target.projectId, request.title, locale, request.description,
          [...request.specKeys], [...request.principleKeys], request.destinationRef, [...request.contextChangeIds], request.commandId, ...(request.delivery ? [request.delivery] as const : []));
        publishProjectReceipt(target, "create", { kind: "change", value });
        return value;
      });
    } catch (error) {
      markDraftCreationFailed(target.projectId, request.commandId, error);
      markActionResultKnown(target.projectId, request.commandId);
      return;
    }
    if (request.matches()) { scope.setSelectedChangeId(saved.id); resetChangeEditor(); }
    await saveServices(saved.id, request);
  }

  function startFormCreation(request: FormCreationRequest) {
    beginActionRequest(target, { projectId: target.projectId, changeId: null, commandId: request.commandId,
      definition: { kind: "draftCreation", source: "form", busy: true, readOnOpen: true } });
    retainDraftCreation(target.projectId, request.commandId, {
      source: "form",
      start: () => { void startFormCreation(request); },
      serviceSave: async () => {
        const observed = await getDraftCreationCommand(target.projectId, request.commandId, locale).catch(() => null);
        const changeId = observed?.createdChange?.id;
        if (!changeId) return;
        updateDefinitionPresentation(target.projectId, request.commandId, { kind: "draftCreation", source: "form", busy: true, readOnOpen: true });
        await saveServices(changeId, request);
      },
    });
    return runFormCreation(request);
  }

  async function saveChange() {
    if (!selectedProject || !scope.changeCreationDraft.title.trim() || target.store.getState().operations.tasks.create?.pending) return;
    const draft = updateChangeCreationDraft(scope.changeCreationDraft, {
      specKeys: scope.changeCreationDraft.specKeys, principleKeys: scope.changeCreationDraft.principleKeys,
      contextChangeIds: scope.changeCreationDraft.contextChangeIds, selectedServiceIds: scope.changeCreationDraft.selectedServiceIds,
    });
    const destination = draft.destinationRef.trim() || scope.targetRef.trim() || null;
    const matches = edits.capture("creation");
    const signature = JSON.stringify([target.projectId, draft.title.trim(), draft.description.trim(), destination,
      [...draft.specKeys], [...draft.principleKeys], [...draft.contextChangeIds],draft.delivery]);
    const commandId = pendingFormCommand.current?.signature === signature
      ? pendingFormCommand.current.commandId : crypto.randomUUID();
    pendingFormCommand.current = { signature, commandId };
    await startFormCreation({
      delivery: draft.delivery || draft.description.trim()
        ? { requirements: [], materials: [], ...draft.delivery, plan: draft.description.trim() || draft.title.trim() }
        : undefined,
      commandId, title: draft.title.trim(), description: draft.description.trim() || (draft.delivery ? draft.title.trim() : ""), destinationRef: destination,
      specKeys: [...draft.specKeys], principleKeys: [...draft.principleKeys], contextChangeIds: [...draft.contextChangeIds],
      selectedServiceIds: [...draft.selectedServiceIds], matches,
    });
  }

  type CancelledCreationRequest = {
    commandId: string; requestKey: string; key: string; source: ChangeSummary; openDraft: (draft: Change) => void;
  };
  async function runCancelledCreation(request: CancelledCreationRequest) {
    const { source, commandId, key, requestKey, openDraft } = request;
    const matches = edits.capture("selection", source);
    let draft: Change;
    try {
      draft = await runProjectTask(target, key, async () => {
        const value = await createDraftFromCancelledPlan(target.projectId, source.id, source.revision, commandId, locale);
        publishProjectReceipt(target, key, { kind: "change", value });
        return value;
      });
    } catch (error) {
      markDraftCreationFailed(target.projectId, commandId, error);
      markActionResultKnown(target.projectId, commandId);
      return;
    }
    let observed: DraftCreationCommand | null = null;
    let readFailure: unknown = null;
    try {
      observed = await getDraftCreationCommand(target.projectId, commandId, locale);
    } catch (error) {
      readFailure = error;
    }
    markActionResultKnown(target.projectId, commandId);
    if (readFailure != null) {
      updateDefinitionPresentation(target.projectId, commandId,
        { kind: "draftCreation", source: "cancelled", busy: false, readOnOpen: true, error: readFailure });
      return;
    }
    const complete = observed?.action == null || observed.action.status === "completed";
    if (!complete) {
      updateDefinitionPresentation(target.projectId, commandId,
        { kind: "draftCreation", source: "cancelled", busy: false, readOnOpen: true });
      return;
    }
    draftFromPlanCommands.current.delete(requestKey);
    try { window.localStorage.removeItem(requestKey); } catch {  }
    forgetDraftCreation(target.projectId, commandId);
    closeAction(target.projectId, commandId);
    if (matches()) openDraft(draft);
  }
  function startCancelledCreation(request: CancelledCreationRequest) {
    beginActionRequest(target, { projectId: target.projectId, changeId: null, commandId: request.commandId,
      definition: { kind: "draftCreation", source: "cancelled", busy: true, readOnOpen: true } });
    retainDraftCreation(target.projectId, request.commandId,
      { source: "cancelled", start: () => { void startCancelledCreation(request); } });
    return runCancelledCreation(request);
  }

  async function createDraftFromPlan(source: ChangeSummary, openDraft: (draft: Change) => void) {
    if (source.stage !== "Cancelled" || selectedProject?.id !== source.projectId || source.projectId !== target.projectId) return;
    const key = `draftFromPlan:${source.id}`;
    const operations = target.store.getState().operations;
    if (operations.tasks[key]?.pending || operations.tasks[`delete:${source.id}`]?.pending || operations.changes[source.id]) return;
    const requestKey = `sdable:draft-from-plan:${JSON.stringify([source.projectId, source.id, source.revision])}`;
    let commandId = draftFromPlanCommands.current.get(requestKey) ?? crypto.randomUUID();
    try {
      commandId = window.localStorage.getItem(requestKey) ?? commandId;
      window.localStorage.setItem(requestKey, commandId);
    } catch {  }
    draftFromPlanCommands.current.set(requestKey, commandId);
    await startCancelledCreation({ commandId, requestKey, key, source, openDraft });
  }

  async function deleteSelectedChange(change: ChangeSummary, confirmed = false, originalCleanup?: ChangeDeleteConfirmation["originalCleanup"]) {
    if (!selectedProject || change.projectId !== target.projectId || change.stage === "Done"
      || target.store.getState().operations.tasks[`draftFromPlan:${change.id}`]?.pending) return;
    const removal = originalCleanup?.kind === "remove" || (!originalCleanup && change.stage === "Cancelled");
    let impact: ChangeDeleteConfirmation["impact"];
    let impactFailure: unknown;
    if (!removal) {
      try { impact = await readChangeDeleteImpact(target.projectId, change.id) ?? undefined; }
      catch (reason) { impactFailure = reason; }
    }
    const shown = scope.changeDeleteConfirmation?.impact;
    if (!confirmed) {
      scope.setChangeDeleteConfirmation({ change, status: "confirming", ...(impact ? { impact } : {}) });
      return;
    }
    if (!removal && impactFailure != null) {
      scope.setChangeDeleteConfirmation({ change, status: "confirming", ...(shown ? { impact: shown } : {}),
        error: toAppResponseError(impactFailure, scope.t.unknownError) });
      return;
    }
    if (!removal
      && (impact?.initiativeId !== shown?.initiativeId
        || impact?.title !== shown?.title
        || (impact?.completes ?? false) !== (shown?.completes ?? false))) {
      scope.setChangeDeleteConfirmation({ change, status: "confirming", ...(impact ? { impact } : {}) });
      return;
    }
    const key = `delete:${change.id}`;
    if (target.store.getState().operations.tasks[key]?.pending) return;
    const matches = edits.capture("deletion");
    scope.setChangeDeleteConfirmation({ change, status: "deleting", ...(impact ? { impact } : {}), ...(originalCleanup ? { originalCleanup } : {}) });
    const deleted = (remainingWorkspaceFailure?: import("../../types/cleanup").CleanupResult["remainingWorkspaceFailure"], cleanupStatusUnknown = false) => {
      if (!matches()) return;
      edits.advance("deletion");
      if (edits.latest.current.selectedChange?.id === change.id) { scope.setSelectedChangeId(null); scope.setWorkspaceView(workspace.read(target.projectId).route.returnTo ?? "board"); }
      scope.setChangeDeleteConfirmation({ change, status: "deleted", ...(impact ? { impact } : {}), ...(originalCleanup ? { originalCleanup } : {}), ...(cleanupStatusUnknown ? { cleanupStatusUnknown } : {}), ...(remainingWorkspaceFailure ? { remainingWorkspaceFailure } : {}) });
    };
    try {
      const receipt = await runProjectTask(target, key, async () => {
        const kind = originalCleanup?.kind ?? (change.stage === "Cancelled" ? "remove" : "delete");
        const result = await (kind === "remove" ? removeChange : deleteChange)(target.projectId, change.id, originalCleanup?.expectedRevision ?? change.revision, locale);
        publishProjectReceipt(target, key, { kind: "deleted" });
        return result;
      });
      deleted(receipt?.remainingWorkspaceFailure);
    } catch (reason) {
      let retryChange = change;
      try {
        const current = await getChangeSummary(target.projectId, change.id);
        if (change.stage !== "Cancelled" && current.stage === "Cancelled") {
          await changeDetailReads.read(target, change.id, current.revision, 0);
          const detail = currentChangeDetail(target.store.getState().details[change.id] ?? emptyChangeDetail, current.revision);
          publishProjectReceipt(target, key, { kind: "deleted" });
          deleted(detail?.cleanupProgress?.workspaceCleanup?.remainingFailure, detail === null);
          return;
        }
        retryChange = current;
      } catch {  }
      if (matches()) scope.setChangeDeleteConfirmation({ change: retryChange, status: "failed", ...(impact ? { impact } : {}), ...(originalCleanup ? { originalCleanup } : {}), error: toAppResponseError(reason, scope.t.unknownError) });
    }
  }
  return {
    branchConfirmation: branchConfirmation && branchConfirmation.projectId === selectedProject?.id && branchConfirmation.changeId === selectedChange?.id && branchConfirmation.revision === selectedChange.revision ? branchConfirmation : null,
    cancelBranchConfirmation: closeDraftSectionEditor,
    resetChangeEditor, openNewChangeEditor, openChangeProposal, openDraftSectionEditor, closeDraftSectionEditor,
    saveDraftSection, saveDraftDelivery, saveDraftPrincipleKeys, addDraftVisualResult, removeDraftRequirement, deleteSelectedChange, createDraftFromPlan, saveChange, saveContextChanges,
    creatingDraftFromPlan: Boolean(selectedChange && tasks[`draftFromPlan:${selectedChange.id}`]?.pending),
    savingChange: Boolean(selectedChange ? tasks[`draft:${selectedChange.id}`]?.pending : tasks.create?.pending),
    deletingChangeId: Object.entries(tasks).find(([key, value]) => key.startsWith("delete:") && value.pending)?.[0].slice(7) ?? null,
  };
}
