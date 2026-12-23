import type { AppResponse } from "./errors.ts";

export type StorageStatus = "current" | "upgradeable" | "missing" | "pending" | "unknown" | "future" | "corrupt";
export type StorageFinding = {
  scope: "application" | "removal" | "project" | "registry";
  path: string;
  projectId: string | null;
  projectName: string | null;
  status: StorageStatus | null;
  version: number | null;
  error: AppResponse | null;
  originalRequest?: { requestId: string; phase: "restoreStarted" | "restored" | "preparing" | "prepared" | "published" | "completed" };
  stores: { store: string; class: StorageStatus; sourceVersion: string | null; targetVersion: string; detail: string; diagnostics?: AppResponse }[];
};

export type RuntimeStorageInspection = {
  schemaVersion: number; planId: string; maintenanceAvailable: boolean;
  status: "ready" | "upgrade-required" | "recovery-required" | "blocked";
  entries: {relativePath: string; instanceKey: string; kind: string; source: "legacy" | "current"; digest: string; action: "upgrade" | "none" | "retire"}[];
  blockers: { relativePath: string; reason: string }[];
};

export type StorageUpgradeStatus = "pending" | "active" | "completed" | "failed";
export type StorageUpgradeStep = {
  id: string;
  sourceVersion: string;
  targetVersion: string;
  status: StorageUpgradeStatus;
  phase: string | null;
  error: AppResponse | null;
};
export type StorageUpgradeObject = {
  objectId: string;
  sourceVersion: string;
  targetVersion: string;
  committedVersion: string | null;
  status: StorageUpgradeStatus;
  phase: string | null;
  error: AppResponse | null;
  steps: StorageUpgradeStep[];
};

export type PostActivationRecoveryReference =
  | { kind: "change"; projectId: string; changeId: string | null }
  | { kind: "action"; projectId: string; changeId: string | null; actionExecutionId: string }
  | { kind: "workRound"; projectId: string; changeId: string | null; workRoundId: string | null }
  | { kind: "principleTransfer"; projectId: string; scope: "project" | "global" };
export type PostActivationRecoveryFailure = {
  owner: "changeLifecycle" | "governanceContext";
  reference: PostActivationRecoveryReference;
  retryKey: string;
  error: AppResponse;
};
export type PostActivationRecoveryOutcome =
  | { status: "complete" }
  | { status: "failed"; failures: PostActivationRecoveryFailure[] };

export type ProjectCloseState = "quiescing" | "closing" | "handoff" | "failed" | "completed";
export type ProjectCloseSnapshot = {
  requestId: string;
  state: ProjectCloseState;
  failedPhase?: ProjectCloseState | null;
  error?: AppResponse | null;
  preparationPending: boolean;
  otherStopPending?: boolean;
  handoff: boolean;
  retirementDone?: boolean;
  leaseAbsent?: boolean;
  leaseHandedOff?: boolean;
};

export type PreparationSnapshot = {
  requestId: string;
  scope: string;
  projectId: string | null;
  projectSourcePath: string | null;
  projectManagementPath: string | null;
  revision: number;
  status: "preparing" | "ready" | "blocked" | "removed" | "closed";
  lifecyclePhase: "Bootstrapping" | "Inactive" | "Preparing" | "Activating" | "Running" | "Active" | "Quiescing" | "Closing";
  phase: string;
  startedAtMs: number;
  finishedAtMs: number | null;
  error: AppResponse | null;
  projectClose?: ProjectCloseSnapshot | null;
  objects?: StorageUpgradeObject[];
  postActivationRecovery?: PostActivationRecoveryOutcome | null;
};
