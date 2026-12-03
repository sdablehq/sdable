import type { ChangeStage } from "../../types/change";

export type ProjectOpeningIdentity = {
  attempt: number;
  projectId: string;
  sourcePath: string;
  managementPath: string;
};

export type ProjectOpeningRead = "setup" | "workspace" | "semantics" | ChangeStage;

export const REQUIRED_OPENING_READS: readonly ProjectOpeningRead[] = [];

export function projectOpeningReadsReady(
  reads: Partial<Record<ProjectOpeningRead, { status: "completed" | "failed" }>>,
  hasSetup: boolean,
): boolean {
  return (!hasSetup || reads.setup?.status === "completed")
    && REQUIRED_OPENING_READS.every(read => reads[read]?.status === "completed");
}

export type ProjectOpeningReadResult = {
  identity: ProjectOpeningIdentity;
  read: ProjectOpeningRead;
  error: unknown | null;
};

export function sameProjectOpeningIdentity(left: ProjectOpeningIdentity | null | undefined, right: ProjectOpeningIdentity | null | undefined): boolean {
  return left === right || Boolean(left && right && left.attempt === right.attempt
    && left.projectId === right.projectId && left.sourcePath === right.sourcePath
    && left.managementPath === right.managementPath);
}
