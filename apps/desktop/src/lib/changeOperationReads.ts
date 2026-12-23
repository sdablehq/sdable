import { invoke } from "./desktopInvoke";
import type { Change, ChangeGitGraph, ChangeStage } from "../types/change";

export type DraftStartBasis = Pick<Change, "id" | "projectId" | "stage" | "revision" | "title" | "description" | "definitionFingerprint">;
type DraftStartRead = { change: DraftStartBasis; graph: ChangeGitGraph };

export function readDraftStartBasis(projectId: string, changeId: string, minimumRevision: number) {
  return invoke<DraftStartRead | null>("get_draft_start_basis", { projectId, changeId, minimumRevision });
}

export type ReworkReviewBasis = {
  scope?: {id: string; content: string; versions: string[]}[];
  previous?: {candidateBasis: string; observations: import("./desktop").ReviewObservation[]};
  projectId: string;
  changeId: string;
  stage: ChangeStage;
  revision: number;
  candidateBasis: string | null;
  requirementKeys: string[];
};

export function readReworkReviewBasis(projectId: string, changeId: string) {
  return invoke<ReworkReviewBasis>("get_rework_review_basis", { projectId, changeId });
}

export type ChatReadyBasis = {
  projectId: string;
  changeId: string;
  sourceTurnId: string;
  revision: number;
  title: string;
};

export function readChatReadyBasis(projectId: string, changeId: string) {
  return invoke<ChatReadyBasis | null>("get_chat_ready_basis", { projectId, changeId });
}
