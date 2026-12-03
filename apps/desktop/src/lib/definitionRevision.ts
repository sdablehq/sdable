import { invoke } from "./desktopInvoke";
import type { Change } from "../types/change";
import type { DefinitionRevisionProposal, ElicitationResponse, SavedRevisionDecision } from "../types/agentInteraction";

export type RevisionDecision = ElicitationResponse["action"];
export type RevisionApplication = {
  proposal: DefinitionRevisionProposal;
  fingerprint: string;
  decision: SavedRevisionDecision | null;
  status: "projectionPending" | "completed" | "notAdopted" | "unconfirmed";
  planId?: string;
  versionId?: string;
};

export function readDefinitionRevision(projectId: string, changeId: string, revision: number, planId?: string | null, versionId?: string | null) {
  return invoke<RevisionApplication>("read_definition_revision", { projectId, changeId, revision, planId: planId ?? null, versionId: versionId ?? null });
}

export function decideDefinitionRevision(projectId: string, changeId: string, revision: number, fingerprint: string, action: RevisionDecision | "resume", planId?: string | null, versionId?: string | null) {
  return invoke<Change>("decide_definition_revision", { projectId, changeId, revision, fingerprint, action, planId: planId ?? null, versionId: versionId ?? null });
}
