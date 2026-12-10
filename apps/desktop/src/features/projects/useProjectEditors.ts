import { useState } from "react";
import type { Project } from "../../types/project";
import type { EvidenceRecord } from "../../types/evidence";
import type { ChangeDeleteConfirmation } from "./projectActionScope";

export function useProjectEditors() {
  const [evidenceDialog, setEvidenceDialog] = useState<EvidenceRecord | null>(null);
  const [targetRef, setTargetRef] = useState("HEAD");
  const [pendingPath, setPendingPath] = useState<string | null>(null);
  const [pendingRebindProjectId, setPendingRebindProjectId] = useState<string | null>(null);
  const [aboutOpen, setAboutOpen] = useState(false);
  const [principleEditorKey, setPrincipleEditorKey] = useState<string | null>(null);
  const [principleEditField, setPrincipleEditField] = useState<"title" | "content" | "all" | null>(null);
  const [principleTitleDraft, setPrincipleTitleDraft] = useState("");
  const [principleContentDraft, setPrincipleContentDraft] = useState("");
  const [principleScopeDraft, setPrincipleScopeDraft] = useState<"global" | "project">("project");
  const [principleApplicationDraft, setPrincipleApplicationDraft] = useState<"base" | "optional">("optional");
  const [deletingPrincipleKey, setDeletingPrincipleKey] = useState<string | null>(null);
  const [removalProject, setRemovalProject] = useState<Project | null>(null);
  const [confirmingOpenSpecRemoval, setConfirmingOpenSpecRemoval] = useState(false);
  const [changeDeleteConfirmation, setChangeDeleteConfirmation] = useState<ChangeDeleteConfirmation | null>(null);
  const [newChangeTitle, setNewChangeTitle] = useState("");
  const [newChangeDescription, setNewChangeDescription] = useState("");
  const [newChangeDestinationRef, setNewChangeDestinationRef] = useState("");
  const [newChangeSpecKeys, setNewChangeSpecKeys] = useState<string[]>([]);
  const [newChangePrincipleKeys, setNewChangePrincipleKeys] = useState<string[]>([]);
  const [draftEditSection, setDraftEditSection] = useState<"title" | "description" | "targetRef" | null>(null);
  return {
    evidenceDialog,
    setEvidenceDialog,
    targetRef,
    setTargetRef,
    pendingPath,
    setPendingPath,
    pendingRebindProjectId,
    setPendingRebindProjectId,
    aboutOpen,
    setAboutOpen,
    principleEditorKey,
    setPrincipleEditorKey,
    principleEditField,
    setPrincipleEditField,
    principleTitleDraft,
    setPrincipleTitleDraft,
    principleContentDraft,
    setPrincipleContentDraft,
    principleScopeDraft,
    setPrincipleScopeDraft,
    principleApplicationDraft,
    setPrincipleApplicationDraft,
    deletingPrincipleKey,
    setDeletingPrincipleKey,
    removalProject,
    setRemovalProject,
    confirmingOpenSpecRemoval,
    setConfirmingOpenSpecRemoval,
    changeDeleteConfirmation,
    setChangeDeleteConfirmation,
    newChangeTitle,
    setNewChangeTitle,
    newChangeDescription,
    setNewChangeDescription,
    newChangeDestinationRef,
    setNewChangeDestinationRef,
    newChangeSpecKeys,
    setNewChangeSpecKeys,
    newChangePrincipleKeys,
    setNewChangePrincipleKeys,
    draftEditSection,
    setDraftEditSection,
  };
}
