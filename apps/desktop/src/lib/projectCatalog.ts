import type { OpenSpecSpecDirectory, PrincipleRecord, SemanticDocument } from "../types/semantics";
import { invoke } from "./desktopInvoke";

export function inspectProjectOpenSpec(projectId: string): Promise<OpenSpecSpecDirectory> {
  return invoke("inspect_project_openspec", { projectId });
}

export function readProjectOpenSpecDocument(projectId: string, key: string): Promise<SemanticDocument> {
  return invoke("read_project_openspec_document", { projectId, key });
}

export function listProjectPrinciples(projectId: string): Promise<PrincipleRecord[]> {
  return invoke("list_project_principles", { projectId });
}
