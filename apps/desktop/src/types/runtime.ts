import type { CheckItem } from "./checks.ts";
import type { Change } from "./change.ts";

export type RuntimePresentation = "embeddedWeb" | "nativeWindow" | "deviceSurface";
export interface PreviewBundleRequirement { id: string; label: string; ready: boolean; detail?: string | null; missingDefaultPath: boolean; configurable: boolean }
export interface PreviewBundleStatus { checks: CheckItem[];
  checked: boolean; id: "web" | "tauri"; name: string; group: "preview"; sourceKind: "release" | "test"; version: string | null; installedVersion?: string | null; installedPath?: string | null; catalogUrl?: string | null; installed: boolean; inUse: boolean; cleanupPending: boolean; updateAvailable: boolean; ready: boolean; requirements: PreviewBundleRequirement[]; error?: string | null; diagnostic?: import("./errors.ts").AppResponse | null }
export type TiltStatus = BaseComponentStatus<"tilt">;
export type CuaStatus = BaseComponentStatus<"cua"> & { controlSupported: boolean };
export type KataStatus = BaseComponentStatus<"kata">;
export interface BaseComponentStatus<Id extends "tilt" | "cua" | "kata"> { checks: CheckItem[];
  checked: boolean; id: Id; name: string; sourceKind: "release" | "test"; group: "base";
  installed: boolean; ready: boolean; updateAvailable: boolean; version: string | null; installedVersion?: string | null; installedPath?: string | null; inUse: boolean; cleanupPending: boolean;
  error?: string | null; diagnostic?: import("./errors.ts").AppResponse | null;
}
export interface ExecutionUnreadyComponent { id: string; name: string; serviceId?: string | null; reason: "missing" | "updateRequired" | "dependencies" }
export interface ExecutionUnready { unready: { components: ExecutionUnreadyComponent[]; checks: CheckItem[] } }


export interface ServiceBundleReference { id: string; version: string; digest: string }
export interface ServiceConfigurationInput { name: string; bundleId: string; configuration: Record<string, unknown> }
export interface ProjectServiceConfiguration {
  formatVersion: 1;
  name: string;
  bundle: ServiceBundleReference;
  configuration: Record<string, unknown>;
  dependsOnServiceIds: string[];
  presentation: RuntimePresentation | null;
  timeoutSeconds: number;
}
export interface ProjectServiceDefinition extends ProjectServiceConfiguration { id: string; revision: number }

export interface ChangeRuntimeSelection { inheritProjectDefaults: boolean; projectId: string; changeId: string; selectedServiceIds: string[]; revision: number; updatedAtMs: number }
export interface ProjectServiceReadiness { checks: CheckItem[]; serviceId: string; ready: boolean; reason?: string | null; qualifiedTargetRef?: string | null }
export interface TauriPreviewIntegrationChange { path: string; operation: "create" | "modify"; patch: string }
export interface TauriPreviewIntegrationPlan { checks: CheckItem[];
  status: "ready" | "changesRequired";
  revision: string;
  additions: string[];
  changes: TauriPreviewIntegrationChange[];
  reason?: string | null;
}
export type ServiceRuntimeState = "pending" | "starting" | "ready" | "failed" | "stopping" | "stopped" | "unknown";
export type PreviewServiceState = "created" | "running" | "exited" | "failed" | "unknown";
export interface PreviewServiceObservation { service: string; state: PreviewServiceState; health?: string | null; exitCode?: number | null; error?: string | null; diagnostic?: import("./errors.ts").AppResponse | null }
export interface PreviewNativeRuntimeIdentity { instanceKey: string; pid: number; startedAt: string; supervisorPid: number; supervisorStartedAt: string; executablePath: string; applicationIdentifier: string; appDataDirectory: string }
export interface PreviewCapture { targetObservation?: Record<string, unknown> | null; windowStateError?: string | null; webviewWindowState?: { label: string; isFullscreen: boolean; observedAtMs: number; runtimeIdentity?: PreviewNativeRuntimeIdentity | null } | null; id: string; sourceTurnId?: string | null; route: string; filePath: string; createdAtMs: number; requirementKeys: string[]; evidenceRationale?: string | null; observationRevision?: number | null }
export interface RegisteredPreviewCapture {
  projectId: string; changeId: string; attemptId: string; sourceServiceId: string;
  sourceRuntimeRevision?: number | null; sourceRuntimeBasisDigest?: string | null;
  sourceBundle?: ServiceBundleReference | null; capture: PreviewCapture;
}
export interface PreviewCapabilities { expand: boolean }
export interface AttemptPreviewState { capabilities?: PreviewCapabilities; kind: "web" | "tauri"; state: "preparing" | "ready" | "failed" | "stopped"; presentation: RuntimePresentation; endpoint?: string | null; nativeSurfaceRef?: string | null; error?: string | null; diagnostic?: import("./errors.ts").AppResponse | null }
export interface AttemptServiceBinding {
  orchestrationDirectory?: string | null;
  failureKind?: "startFailed" | "processExited" | "dependencyFailed" | "orchestratorFailed" | "readinessFailed" | "cleanupFailed" | null;
  projectId: string;
  changeId: string;
  attemptId: string;
  serviceId: string;
  runtimeRevision: number;
  runtimeBasisDigest: string;
  runtimeInstanceName: string;
  worktreePath: string;
  state: ServiceRuntimeState;
  phase?: "prepare" | "setup" | "start" | "readiness" | "preview" | "stop" | null;
  resourceRef?: string | null;
  endpoint?: string | null;
  lastError?: string | null;
  diagnostic?: import("./errors.ts").AppResponse | null;
  observations: PreviewServiceObservation[];
  preview?: AttemptPreviewState | null;
}

export type PreviewConsumerKind = "viewer" | "agentCapture";
export interface PreviewActivity { viewerCount: number; automation?: PreviewConsumerKind | null; takeoverPending?: boolean }
export type ExecutionReadinessBlocker = "serviceNotReady";
export interface ProjectExecutionReadiness { checks: CheckItem[]; eligible: boolean; blockers: ExecutionReadinessBlocker[] }
export type ProjectExecutionReadinessMap = Record<string, ProjectExecutionReadiness>;
export type SetupTestStatus = "running" | "passed" | "failed";
export type SetupTestPhase = "allocateWorkspace" | "setup" | "start" | "readiness" | "preview" | "cleanup";
export interface StartupTestNode { service: ProjectServiceDefinition; status: SetupTestStatus | null; phase: SetupTestPhase; endpoint: string | null; error: string | null; diagnostic?: import("./errors.ts").AppResponse | null; logs: string }
export interface ProjectStartupTestRun { id: string; projectId: string; selectedServiceIds: string[]; targetRef: string; nodes: StartupTestNode[]; status: SetupTestStatus; phase: SetupTestPhase; setupStdout: string; setupStderr: string; error: string | null; diagnostic?: import("./errors.ts").AppResponse | null; workspacePath: string | null; cleanupComplete: boolean; startedAtMs: number; finishedAtMs: number | null; revision: number }
export interface StartupTestView { run: ProjectStartupTestRun | null; configurationCurrent: boolean; running: boolean; cancelling: boolean; warnings: { serviceId: string; testedVersion: string; currentVersion: string }[]; blockedReason: string | null; blockedDiagnostic?: import("./errors.ts").AppResponse | null }
export interface ApproveAndRunSuccess { change: Change; services: AttemptServiceBinding[]; sessionId: string }
export type ApproveAndRunResult = ApproveAndRunSuccess | ExecutionUnready;
export interface ResumeChangeExecutionSuccess { change: Change; services: AttemptServiceBinding[]; sessionId: string }
export type ResumeChangeExecutionResult = ResumeChangeExecutionSuccess | ExecutionUnready;
export interface ReworkChangeResult { change: Change }
export type ChangeStartResult = ResumeChangeExecutionSuccess | ReworkChangeResult;
export type RecoveredChangeResult = ChangeStartResult | ExecutionUnready;
export interface StopProjectExecutionFailure { target: "agentTurns" | "agentSessions" | "attemptServices"; resourceId: string; serviceId?: string; error: string; diagnostic?: import("./errors.ts").AppResponse | null }
export interface StopProjectExecutionResult { stoppedChangeCount: number; stoppedRuntimeCount: number; cancelledTurnCount: number; stoppedChanges: Change[]; stoppedRuntimes: AttemptServiceBinding[]; cancelledTurnSessionIds: string[]; releasedTransportSessionIds: string[]; preservedSessionIds: string[]; failures: StopProjectExecutionFailure[] }

export interface AttemptResourceMetrics {
  sampledAtMs: number;
  cpuCores: number;
  processRssBytes: number;
  peakProcessRssBytes: number;
  coverage: "ownedProcesses";
  generation: string;
  diagnostics: import("./errors.ts").AppResponse[];
  processes: { pid: number; name: string; cpuCores: number; rssBytes: number }[];
}

export interface AttemptWorkspaceUsage { workspacePath: string; bytes: number; files: number; }

export interface LogCursor { generation: string; offset: number; anchor: number[] }
export interface LogBatch<E = import("./errors.ts").AppResponse> { source: string; cursor: LogCursor | null; start: number; content: string; discontinuity: boolean; hasMore: boolean; error: E | null }
