export type GitStatus = "existing" | "initialized";

export interface Project {
  id: string;
  name: string;
  sourcePath: string;
  sdablePath: string;
  managementPath: string;
  gitStatus: GitStatus;
  available: boolean;
}

export type ProjectIntakeEffectState = "existing" | "willCreate";

export interface ProjectIntakePlan {
  sourcePath: string;
  directoryState: "empty" | "existing";
  sdable: ProjectIntakeEffectState;
  git: ProjectIntakeEffectState;
  openSpec: ProjectIntakeEffectState;
}

export interface GitObservation {
  head: string | null;
  branch: string | null;
  refs: string[];
  trackedChanges: string[];
  untracked: string[];
  conflicts: string[];
}

export interface ManagedWorktreeObservation {
  path: string;
  git: GitObservation;
}

export interface ManagedWorktree {
  path: string;
  branch: string | null;
  targetRef: string;
  head: string | null;
}

export type ChangeListPage = "board" | "allChanges" | "cancelled";
export type ProjectWorkspaceView = ChangeListPage | "creation" | "detail" | "chat" | "preview" | "exploration";
