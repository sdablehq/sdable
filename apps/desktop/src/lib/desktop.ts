import type { ChangeSummary } from "../types/change";
import { invoke } from "./desktopInvoke";
import type { PredefinedHumanInput } from "./predefinedMessage";
import { Channel } from "@tauri-apps/api/core";
import { errorLocale } from "./errorReporting.ts";
import type { AcceptObservation } from "../types/acceptObservation";
import type { PreviewBrowserView, PreviewBrowserTarget, PreviewBrowserInput, PreviewBrowserInputResult } from "@sdable/preview-contracts/browser-protocol";
import type { ChangeListQuery, ChangeQueryPage } from "../types/changeQuery";
import type { WorkspacePreparationRun, WorkspacePreparationSettings } from "../types/workspacePreparation";
import type { Project, ProjectIntakePlan } from "../types/project";
import type { AcceptClosingRemaining, AcceptExecution, AcceptPreparation, AcceptPreflight, Change } from "../types/change";
import type { OpenSpecInitResult, OpenSpecRuntimeStatus, OpenSpecUninstallResult, PrincipleRecord, ProjectGovernanceSelection } from "../types/semantics";
import type { AgentAuthenticationOptionStatus, AgentConfiguration, AgentConnectorUpdateState, AgentConnectorStatus, AgentMetadataCache, AgentPermissionMode, AgentSession, AgentTurn, AgentTurnResult, CustomAgentDefinition, SessionMessageSource, SessionSpace, SessionSubject } from "../types/session";
import type { ChangeProjection } from "../types/projection";
import type { EvidenceRecord } from "../types/evidence";
import type { EvidenceReviewDetail, EvidenceReviewPage, ReviewPreviewContext } from "../types/evidenceReview";
import type { ApproveAndRunResult, AttemptServiceBinding, ChangeRuntimeSelection, PreviewBundleStatus, TiltStatus, CuaStatus, KataStatus, ExecutionUnready, ServiceConfigurationInput, ProjectServiceDefinition, ProjectServiceReadiness, PreviewActivity, PreviewCapture, ProjectExecutionReadinessMap, ProjectStartupTestRun, StartupTestView, ResumeChangeExecutionResult, ReworkChangeResult, TauriPreviewIntegrationPlan } from "../types/runtime";
import type { AgentTrigger } from "../types/agentIntent";
import type { GuideDraftInput, GuideRecord, GuideSource } from "../types/guide";
import { type Locale } from "../i18n/locales.ts";
import type { StartupDiagnostic } from "../types/startup";
import type { ApplicationConfiguration } from "../types/applicationConfiguration";
import type { SetupGuidePreferences } from "../types/preferences";
import type { AppExitRequest, AppExitResult } from "../types/appExit";
import type { PreparationSnapshot } from "../types/storage";

function currentLocale(): Locale {
  return errorLocale();
}

export { invoke } from "./desktopInvoke";

export function isDesktopShellAvailable(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export async function resolveAppExit(requestId: string, confirmed: boolean): Promise<AppExitResult | null> {
  return invoke<AppExitResult | null>("resolve_app_exit", { requestId, confirmed });
}

export async function forceQuitApp(requestId: string): Promise<void> {
  return invoke<void>("force_quit_app", { requestId });
}

export async function returnFromAppUpdate(): Promise<void> {
  return invoke<void>("return_from_app_update");
}

export async function getAppExitRequest(): Promise<AppExitRequest | null> {
  return invoke<AppExitRequest | null>("get_app_exit_request");
}


export function getApplicationConfiguration(): Promise<ApplicationConfiguration> {
  return invoke<ApplicationConfiguration>("get_application_configuration");
}

export function getSetupGuidePreferences(): Promise<SetupGuidePreferences> {
  return invoke<SetupGuidePreferences>("get_setup_guide_preferences");
}

export function setGlobalSetupGuideCompleted(completed: boolean): Promise<SetupGuidePreferences> {
  return invoke<SetupGuidePreferences>("set_global_setup_guide_completed", { completed });
}

export async function checkPreviewBundles(): Promise<PreviewBundleStatus[]> {
  return invoke<PreviewBundleStatus[]>("check_preview_bundles");
}

export async function listPreviewBundles(): Promise<PreviewBundleStatus[]> {
  return invoke<PreviewBundleStatus[]>("list_preview_bundles");
}

export async function checkTilt(): Promise<TiltStatus> {
  return invoke<TiltStatus>("check_tilt");
}
export async function listTilt(): Promise<TiltStatus> {
  return invoke<TiltStatus>("list_tilt");
}
export function manageKata(action: "status" | "check" | "install" | "remove") {
  return invoke<KataStatus | null>("manage_kata", { action }, { reportFailure: false });
}
export function manageCua(action: "status" | "check" | "install" | "remove") {
  return invoke<CuaStatus>("manage_cua", { action }, { reportFailure: false });
}

export async function installTilt(): Promise<TiltStatus> {
  return invoke<TiltStatus>("install_tilt");
}
export async function uninstallTilt(): Promise<TiltStatus> {
  return invoke<TiltStatus>("uninstall_tilt");
}

export async function installPreviewBundle(bundleId: PreviewBundleStatus["id"]): Promise<PreviewBundleStatus> {
  return invoke<PreviewBundleStatus>("install_preview_bundle", { bundleId });
}

export async function upgradePreviewBundle(bundleId: PreviewBundleStatus["id"]): Promise<PreviewBundleStatus> {
  return invoke<PreviewBundleStatus>("upgrade_preview_bundle", { bundleId });
}

export async function uninstallPreviewBundle(bundleId: PreviewBundleStatus["id"]): Promise<PreviewBundleStatus> {
  return invoke<PreviewBundleStatus>("uninstall_preview_bundle", { bundleId });
}

export async function retryPreviewBundleCleanup(bundleId: PreviewBundleStatus["id"]): Promise<PreviewBundleStatus> {
  return invoke<PreviewBundleStatus>("retry_preview_bundle_cleanup", { bundleId });
}

export async function listProjectServices(projectId: string): Promise<ProjectServiceDefinition[]> {
  return invoke<ProjectServiceDefinition[]>("list_project_services", { projectId });
}

async function saveProjectService(projectId: string, service: ServiceConfigurationInput, serviceId?: string, expectedRevision?: number): Promise<ProjectServiceDefinition> {
  return invoke<ProjectServiceDefinition>("save_project_service", { projectId, service, serviceId, expectedRevision });
}

export async function createProjectService(projectId: string, service: ServiceConfigurationInput): Promise<ProjectServiceDefinition> {
  return saveProjectService(projectId, service);
}

export async function updateProjectService(projectId: string, serviceId: string, service: ServiceConfigurationInput, expectedRevision: number): Promise<ProjectServiceDefinition> {
  return saveProjectService(projectId, service, serviceId, expectedRevision);
}

export async function disconnectProjectServiceDependency(projectId: string, serviceId: string, dependencyServiceId: string, expectedRevision: number): Promise<ProjectServiceDefinition> {
  return invoke("disconnect_project_service_dependency", { projectId, serviceId, dependencyServiceId, expectedRevision });
}

export async function deleteProjectService(projectId: string, serviceId: string): Promise<ProjectServiceDefinition[]> {
  return invoke<ProjectServiceDefinition[]>("delete_project_service", { projectId, serviceId });
}

export async function getChangeRuntimeSelection(projectId: string, changeId: string): Promise<ChangeRuntimeSelection | null> {
  return invoke<ChangeRuntimeSelection | null>("get_change_runtime_selection", { projectId, changeId });
}

export async function setChangeRuntimeSelection(projectId: string, changeId: string, selectedServiceIds: string[] | null, expectedRevision: number): Promise<ChangeRuntimeSelection> {
  return invoke<ChangeRuntimeSelection>("set_change_runtime_selection", { projectId, changeId, selectedServiceIds, expectedRevision });
}

export async function getProjectServiceReadiness(projectId: string): Promise<ProjectServiceReadiness[]> {
  return invoke<ProjectServiceReadiness[]>("get_project_service_readiness", { projectId });
}

export async function inspectTauriPreviewIntegration(projectId: string, serviceId: string): Promise<TauriPreviewIntegrationPlan> {
  return invoke<TauriPreviewIntegrationPlan>("inspect_tauri_preview_integration", { projectId, serviceId });
}

export async function applyTauriPreviewIntegration(projectId: string, serviceId: string, expectedRevision: string, commandId: string): Promise<TauriPreviewIntegrationPlan> {
  return invoke<TauriPreviewIntegrationPlan>("apply_tauri_preview_integration", { confirmation: true, expectedRevision, projectId, serviceId, commandId });
}

let projectReadinessRequest: { key: string; promise: Promise<ProjectExecutionReadinessMap> } | null = null;

export async function getProjectExecutionReadiness(projectId: string, changeIds: string[]): Promise<ProjectExecutionReadinessMap> {
  const normalizedChangeIds = [...new Set(changeIds)].sort();
  const key = `${projectId}\0${normalizedChangeIds.join("\0")}`;
  if (projectReadinessRequest?.key === key) return projectReadinessRequest.promise;
  const promise = invoke<ProjectExecutionReadinessMap>("get_project_execution_readiness", { projectId, changeIds: normalizedChangeIds });
  projectReadinessRequest = { key, promise };
  const clearRequest = () => {
    if (projectReadinessRequest?.promise === promise) projectReadinessRequest = null;
  };
  void promise.then(clearRequest, clearRequest);
  return promise;
}

export async function testProjectStartup(projectId: string, targetRef: string): Promise<ProjectStartupTestRun> {
  return invoke<ProjectStartupTestRun>("test_project_startup", { projectId, targetRef });
}

export async function cancelProjectStartupTest(projectId: string, runId: string): Promise<void> {
  return invoke<void>("cancel_project_startup_test", { projectId, runId });
}

export async function getProjectStartupTest(projectId: string, targetRef: string): Promise<StartupTestView> {
  return invoke<StartupTestView>("get_project_startup_test", { projectId, targetRef });
}

export async function listAttemptServices(projectId: string): Promise<AttemptServiceBinding[]> {
  return invoke<AttemptServiceBinding[]>("list_attempt_services", { projectId });
}

export interface PreviewRuntimeStatus { services: AttemptServiceBinding[]; operating: boolean; hasStartTargets: boolean; configurationChanged: boolean; execution?: import("../types/action").ActionExecution | null; previewContext: ReviewPreviewContext }
export async function getPreviewRuntimeStatus(projectId: string, changeId: string, executionId?: string): Promise<PreviewRuntimeStatus> {
  return invoke("get_preview_runtime_status", { projectId, changeId, executionId });
}
export type PreviewRuntimeActionResult = { executionId: string } | ExecutionUnready;
export async function previewRuntimeAction(projectId: string, changeId: string, action: "start" | "stop"): Promise<PreviewRuntimeActionResult> {
  return invoke("preview_runtime_action", { projectId, changeId, action });
}

export async function refreshAttemptService(projectId: string, attemptId: string, serviceId: string): Promise<AttemptServiceBinding> {
  return invoke<AttemptServiceBinding>("refresh_attempt_service", { projectId, attemptId, serviceId });
}

export async function readAttemptServiceLogs(projectId: string, attemptId: string, serviceId: string, cursors: Record<string, import("../types/runtime").LogCursor> = {}): Promise<import("../types/runtime").LogBatch[] | null> {
  return invoke("read_attempt_service_logs", { projectId, attemptId, serviceId, cursors });
}

export async function captureAttemptPreview(projectId: string, attemptId: string, serviceId?: string): Promise<PreviewCapture> {
  return invoke<PreviewCapture>("capture_attempt_preview", { projectId, attemptId, serviceId });
}

export async function getPreviewActivity(projectId: string, attemptId: string, serviceId?: string): Promise<PreviewActivity> {
  return invoke<PreviewActivity>("get_preview_activity", { projectId, attemptId, serviceId });
}

export async function presentAttemptPreview(projectId: string, attemptId: string, serviceId?: string): Promise<void> {
  return invoke<void>("present_attempt_preview", { projectId, attemptId, serviceId });
}

export async function beginPreviewView(projectId: string, attemptId: string, serviceId?: string): Promise<string> {
  return invoke<string>("begin_preview_view", { projectId, attemptId, serviceId });
}

export async function endPreviewActivity(projectId: string, attemptId: string, leaseId: string, serviceId?: string): Promise<void> {
  return invoke<void>("end_preview_activity", { projectId, attemptId, serviceId, leaseId });
}

export async function openPreviewBrowser(projectId: string, attemptId: string, serviceId: string, leaseId: string): Promise<PreviewBrowserView> {
  return invoke("open_preview_browser", { projectId, attemptId, serviceId, leaseId });
}
type PreviewBrowserDelivery =
  | { kind: "view"; delivery: number; view: PreviewBrowserView }
  | { kind: "failed"; error: unknown };

export function subscribePreviewBrowserView(
  projectId: string, attemptId: string, serviceId: string, leaseId: string,
  onView: (view: PreviewBrowserView) => void, onError: (error: unknown) => void,
): () => void {
  let active = true;
  const settle = (subscription: number, delivery: number | null) => invoke<void>("settle_preview_browser_delivery", {
    attemptId, serviceId, leaseId, subscription, delivery,
  });
  const fail = (error: unknown) => { if (active) onError(error); };
  const subscribed = Promise.resolve().then(async () => {
    if (!active) return null;
    const channel = new Channel<PreviewBrowserDelivery>(message => {
      if (!active) return;
      if (message.kind === "failed") { fail(message.error); return; }
      onView(message.view);
      void subscribed.then(async subscription => {
        if (active && subscription !== null) await settle(subscription, message.delivery);
      }).catch(fail);
    });
    await invoke<void>("subscribe_preview_browser_view", { projectId, attemptId, serviceId, leaseId, onView: channel });
    return channel.id;
  });
  void subscribed.catch(fail);
  return () => {
    if (!active) return;
    active = false;
    void subscribed.then(async subscription => {
      if (subscription !== null) await settle(subscription, null);
    }).catch(() => undefined);
  };
}
export async function sendPreviewBrowserInput(projectId: string, attemptId: string, serviceId: string, leaseId: string, target: PreviewBrowserTarget, input: PreviewBrowserInput): Promise<PreviewBrowserInputResult> {
  return invoke("send_preview_browser_input", { projectId, attemptId, serviceId, leaseId, target, input });
}
export async function takeOverNativePreview(projectId: string, attemptId: string, serviceId: string): Promise<void> {
  const leaseId = await beginPreviewView(projectId, attemptId, serviceId);
  try {
    await invoke<void>("takeover_preview_browser", { projectId, attemptId, serviceId, leaseId, native: true });
  } finally {
    await endPreviewActivity(projectId, attemptId, leaseId, serviceId);
  }
}

export async function takeoverPreviewBrowser(projectId: string, attemptId: string, serviceId: string, leaseId: string): Promise<void> {
  return invoke("takeover_preview_browser", { projectId, attemptId, serviceId, leaseId });
}



export async function readPreviewCapture(projectId: string, attemptId: string, captureId: string): Promise<string> {
  return invoke<string>("read_preview_capture", { projectId, attemptId, captureId });
}

export async function deletePreviewCapture(projectId: string, attemptId: string, captureId: string): Promise<void> {
  return invoke("delete_preview_capture", { projectId, attemptId, captureId });
}

export async function listProjects(): Promise<Project[]> {
  return invoke<Project[]>("list_projects");
}

export async function readHostDiagnostics(cursor?: import("../types/runtime").LogCursor): Promise<import("../types/runtime").LogBatch<string>> {
  return invoke<import("../types/runtime").LogBatch<string>>("read_host_diagnostics", { cursor });
}

export async function getStartupDiagnostics(): Promise<StartupDiagnostic[]> {
  return invoke<StartupDiagnostic[]>("get_startup_diagnostics");
}

export { projectScopes } from "../state/project/projectScopes";

export type ChangeProjectionRead = ChangeProjection | { unsupportedContentFormat: true };

export function readChangeProjection(projectId: string, changeId: string): Promise<ChangeProjectionRead> {
  return invoke<ChangeProjectionRead>("get_change_projection", { projectId, changeId });
}

export function getActionObservation(projectId: string, actionId: string): Promise<import("../types/action").ActionObservation> {
  return invoke("get_action_observation", { projectId, actionId });
}


export async function getChangeProjection(projectId: string, changeId: string): Promise<ChangeProjection> {
  const result = await readChangeProjection(projectId, changeId);
  if ("unsupportedContentFormat" in result) throw new Error("Unsupported Change content format");
  return result;
}

export async function getProjectionInvalidationRevision(): Promise<number> {
  return invoke<number>("get_projection_invalidation_revision");
}

export async function admitPreviewCaptureEvidence(projectId: string, changeId: string, requirementKeys: string[], captureId: string, summary: string, outputLocale: Locale): Promise<EvidenceRecord> {
  return invoke<EvidenceRecord>("admit_preview_capture_evidence", { projectId, changeId, requirementKeys, captureId, summary, outputLocale, commandId: crypto.randomUUID() });
}

export async function verifyCandidate(projectId: string, changeId: string, outputLocale: Locale): Promise<import("../types/action").ActionExecution> {
  return invoke<import("../types/action").ActionExecution>("verify_candidate", { projectId, changeId, outputLocale, commandId: crypto.randomUUID() });
}

export async function revealAttemptWorktree(projectId: string, attemptId: string): Promise<void> {
  return invoke("reveal_attempt_worktree", { projectId, attemptId });
}

export async function createChange(projectId: string, title: string, outputLocale: Locale, description = "", specKeys: string[] = [], principleKeys: string[] = [], destinationRef: string | null = null, contextChangeIds: string[] = [], commandId: string = crypto.randomUUID(), draftOriginals?: import("../types/change").Original[], initialSpace?: string): Promise<Change> {
  return invoke<Change>("create_change", {
    projectId,
    title,
    commandId,
    ...(initialSpace ? { initialSpace } : {}),
    ...(draftOriginals?.length ? { draftOriginals } : {}),
    description,
    specKeys,
    principleKeys,
    destinationRef,
    contextChangeIds,
    outputLocale,
  });
}

export async function getDraftCreationCommand(projectId: string, commandId: string, outputLocale: Locale): Promise<import("../types/session").DraftCreationCommand> {
  return invoke("get_draft_creation_command", { projectId, commandId, outputLocale });
}

export async function setChangeContextChanges(projectId: string, changeId: string, contextChangeIds: string[], expectedRevision: number, outputLocale: Locale): Promise<Change> {
  return invoke<Change>("set_change_context_changes", { projectId, changeId, contextChangeIds, expectedRevision, outputLocale, commandId: crypto.randomUUID() });
}

export async function updateChangeDraft(projectId: string, changeId: string, expectedRevision: number, title: string, outputLocale: Locale, description = "", specKeys: string[] = [], principleKeys: string[] = [], destinationRef: string | null = null, draftOriginals?: import("../types/change").Original[]): Promise<Change> {
  return invoke<Change>("update_change_draft", {
    projectId,
    changeId,
    expectedRevision,
    title,
    description,
    specKeys,
    principleKeys,
    destinationRef,
    ...(draftOriginals ? { draftOriginals } : {}),
    commandId: crypto.randomUUID(),
    outputLocale,
  });
}

export async function addVisualResultRequirement(projectId: string, changeId: string, content: string, expectedRevision: number, outputLocale: Locale): Promise<Change> {
  return invoke<Change>("add_visual_result_requirement", {
    projectId,
    changeId,
    content,
    expectedRevision,
    outputLocale,
    commandId: crypto.randomUUID(),
  });
}

export async function removeChangeRequirement(projectId: string, changeId: string, requirementId: string, expectedRevision: number, outputLocale: Locale): Promise<Change> {
  return invoke<Change>("remove_change_requirement", {
    projectId,
    changeId,
    requirementId,
    expectedRevision,
    outputLocale,
    commandId: crypto.randomUUID(),
  });
}

export async function createDraftFromCancelledPlan(projectId: string, changeId: string, expectedRevision: number, commandId: string, outputLocale: Locale): Promise<Change> {
  return invoke<Change>("create_draft_from_cancelled_plan", { projectId, changeId, expectedRevision, commandId, outputLocale });
}

export interface ChangeDeleteImpact {
  initiativeId: string;
  title: string;
  completes: boolean;
}

export async function readChangeDeleteImpact(projectId: string, changeId: string): Promise<ChangeDeleteImpact | null> {
  return invoke<ChangeDeleteImpact | null>("read_change_delete_impact", { projectId, changeId });
}

export async function removeChange(projectId: string, changeId: string, expectedRevision: number, outputLocale: Locale): Promise<import("../types/cleanup").CleanupResult> {
  return invoke<import("../types/cleanup").CleanupResult>("remove_change", { projectId, changeId, expectedRevision, outputLocale });
}

export async function deleteChange(projectId: string, changeId: string, expectedRevision: number, outputLocale: Locale): Promise<import("../types/cleanup").CleanupResult> {
  return invoke<import("../types/cleanup").CleanupResult>("delete_change", {
    projectId,
    changeId,
    expectedRevision,
    outputLocale,
  });
}

export interface ReviewObservation { id: string; requirement: string; scene: string; comment: string; original?: string | undefined }
export interface ReviewComments { requirements: Record<string, string>; overall: string; observations?: ReviewObservation[] }

export interface ReviewDraft { candidateBasis: string; revision: number; draftVersion?: number; comments: ReviewComments }
export function getChangeReview(projectId: string, changeId: string): Promise<ReviewDraft | null> {
  return invoke("get_change_review", { projectId, changeId });
}
export function saveChangeReview(projectId: string, changeId: string, draft: ReviewDraft, commandId: string): Promise<ReviewDraft> {
  return invoke("save_change_review", { projectId, changeId, candidateBasis: draft.candidateBasis, expectedDraftVersion: draft.draftVersion ?? 0, comments: draft.comments, commandId });
}

export async function reworkChangeExecution(projectId: string, changeId: string, expectedRevision: number, outputLocale: Locale, commandId: string = crypto.randomUUID()): Promise<ReworkChangeResult> {
  return invoke<ReworkChangeResult>("rework_change_execution", {
    projectId,
    changeId,
    expectedRevision,
    outputLocale,
    commandId,
  });
}

export async function approveAndRunChange(projectId: string, changeId: string, expectedRevision: number, expectedCommit: string, outputLocale: Locale, commandId: string = crypto.randomUUID()): Promise<ApproveAndRunResult> {
  return invoke<ApproveAndRunResult>("approve_and_run_change", {
    projectId,
    changeId,
    expectedRevision,
    expectedCommit,
    outputLocale,
    commandId,
  });
}

export function readStartupRecoveryOperation(projectId: string, changeId: string): Promise<import("../types/action").ActionExecution | null> {
  return invoke("get_startup_recovery_operation", { projectId, changeId });
}

export async function recoverStartup(projectId: string, changeId: string, outputLocale: Locale, commandId: string, play: boolean): Promise<ResumeChangeExecutionResult> {
  return invoke<ResumeChangeExecutionResult>("recover_startup", { projectId, changeId, outputLocale, commandId, play });
}

export async function stopChange(projectId: string, changeId: string, expectedRevision: number, commandId: string = crypto.randomUUID()): Promise<Change> {
  return invoke<Change>("stop_change_execution", { projectId, changeId, expectedRevision, commandId });
}

export async function getChangeGitGraph(projectId: string, changeId: string): Promise<import("../types/change").ChangeGitGraph> {
  return invoke<import("../types/change").ChangeGitGraph>("get_change_git_graph", { projectId, changeId });
}

export async function stopAcceptChange(projectId: string, changeId: string, executionId: string): Promise<AcceptExecution | null> {
  return invoke<AcceptExecution | null>("stop_accept_change", { projectId, changeId, executionId });
}

export async function preflightAccept(projectId: string, changeId: string, reportFailure = true): Promise<AcceptPreflight> {
  return invoke<AcceptPreflight>("preflight_accept", { projectId, changeId }, { reportFailure });
}

export async function prepareAccept(projectId: string, changeId: string, expectedRevision: number, expectedAcceptanceBasis: string): Promise<AcceptPreparation> {
  return invoke<AcceptPreparation>("prepare_accept", { projectId, changeId, expectedRevision, expectedAcceptanceBasis });
}

export async function discardAcceptPreparation(projectId: string, changeId: string, preparationId: string): Promise<void> {
  return invoke<void>("discard_accept_preparation", { projectId, changeId, preparationId });
}

export async function acceptChange(projectId: string, changeId: string, expectedRevision: number, expectedAcceptanceBasis: string, preparationId: string | null = null, commandId: string = crypto.randomUUID()): Promise<AcceptObservation> {
  return invoke<AcceptObservation>("accept_change", {
    preparationId,
    projectId,
    changeId,
    expectedRevision,
    expectedAcceptanceBasis,
    commandId,
  }, { reportFailure: false });
}

export async function recoverAccept(projectId: string, changeId: string, expectedRevision: number, expectedAcceptanceBasis: string, commandId: string = crypto.randomUUID()): Promise<AcceptObservation> {
  return invoke<AcceptObservation>("recover_accept", { projectId, changeId, expectedRevision, expectedAcceptanceBasis, commandId }, { reportFailure: false });
}

export function forceAcceptClosure(projectId: string, changeId: string, expectedRevision: number, expectedAcceptanceBasis: string, forceRemaining: AcceptClosingRemaining[], commandId: string = crypto.randomUUID()): Promise<AcceptObservation> {
  return invoke<AcceptObservation>("recover_accept", { projectId, changeId, expectedRevision, expectedAcceptanceBasis, commandId, forceRemaining }, { reportFailure: false });
}

export function getAcceptProgress(projectId: string, changeId: string, commandId: string): Promise<AcceptObservation | null> {
  return invoke<AcceptObservation | null>("get_accept_progress", { projectId, changeId, commandId }, { reportFailure: false });
}

export async function listAgentSessions(projectId: string, sessionId?: string): Promise<AgentSession[]> {
  return invoke<AgentSession[]>("list_agent_sessions", { projectId, ...(sessionId ? { sessionId } : {}) });
}

export async function listActionExecutions(projectId: string, scope: import("../types/action").ActionExecutionScope): Promise<import("../types/action").ActionExecution[]> {
  return invoke<import("../types/action").ActionExecution[]>("list_action_executions", { projectId, scope });
}

export async function openAgentAuthConfiguration(adapter: string): Promise<void> {
  return invoke("open_agent_auth_configuration", { adapter });
}

export async function getAgentConfiguration(): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("get_agent_configuration");
}

export async function getAgentCatalog(): Promise<AgentMetadataCache> {
  return invoke<AgentMetadataCache>("get_agent_catalog");
}

export async function checkAgentRuntime(adapter: string, optionId?: string): Promise<void> {
  return invoke("check_agent_runtime", { adapter, optionId });
}

export async function discoverAgentConnectionSources(): Promise<void> {
  return invoke("discover_agent_connection_sources", undefined, { reportFailure: false });
}

export async function prepareAgentTarget(adapter: string): Promise<"connected" | "runtimeUnavailable" | "authenticationRequired"> {
  return invoke("prepare_agent_target", { adapter });
}

export function releaseAgentDraftScope(projectId: string, adapter: string, draftId: string): Promise<void> {
  return invoke<void>("release_agent_draft_scope", { projectId, adapter, draftId }, { reportFailure: false });
}

export async function warmAgentSession(sessionId: string, outputLocale: Locale): Promise<void> {
  return invoke("warm_agent_session", { sessionId, outputLocale });
}

export async function useSystemAgentExecutable(adapter: string): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("use_system_agent_executable", { adapter });
}

export async function useCodexAppExecutable(): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("use_codex_app_executable");
}

export async function getAgentConnectorUpdates(): Promise<AgentConnectorUpdateState[]> {
  return invoke<AgentConnectorUpdateState[]>("get_agent_connector_updates");
}
export async function checkAgentConnectorUpdates(): Promise<AgentConnectorUpdateState[]> {
  return invoke<AgentConnectorUpdateState[]>("check_agent_connector_updates");
}
export async function installAgentConnector(adapter: string, confirmationToken: string): Promise<AgentConnectorStatus> {
  return invoke<AgentConnectorStatus>("install_agent_connector", { adapter, confirmationToken });
}
export async function cancelAgentConnectorInstall(adapter: string): Promise<boolean> {
  return invoke<boolean>("cancel_agent_connector_install", { adapter });
}

export async function setCustomAgents(customAgents: CustomAgentDefinition[], expectedRevision: string): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("set_custom_agents", { customAgents, expectedRevision });
}

export async function runAgentLogin(adapter: string): Promise<AgentAuthenticationOptionStatus> {
  return invoke<AgentAuthenticationOptionStatus>("run_agent_login", { adapter });
}

export async function refreshAgentAccountAuthentication(adapter: string): Promise<AgentAuthenticationOptionStatus> {
  return invoke<AgentAuthenticationOptionStatus>("refresh_agent_account_authentication", { adapter });
}

export async function saveAgentApiKey(adapter: string, apiKey: string): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("save_agent_api_key", { adapter, apiKey });
}

export async function setAgentAuthenticationSelection(adapter: string, authenticationId: string): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("set_agent_authentication_selection", { adapter, authenticationId });
}

export async function removeAgentApiKey(adapter: string): Promise<AgentConfiguration> {
  return invoke<AgentConfiguration>("remove_agent_api_key", { adapter });
}

export {
  enqueueSessionMessage, listSessionMessages, readSessionRealtimeSnapshot, resendSessionMessage, reviseSessionMessage, resumeSessionMessages,
  type MessageAdmissionResult, type QueuedSessionMessage, type SessionMessageInput, type SessionMessageQueue,
} from "./sessionQueueCommands";

export type DefinitionSaveResponse = import("../types/session").DefinitionSaveResult;
export async function confirmDefinitionReview(projectId: string, planId: string, proposalEventId: string, fingerprint: string, commandId: string, outputLocale: Locale): Promise<import("../types/session").DefinitionConfirmationResponse> {
  return invoke("confirm_definition_review", { projectId, planId, proposalEventId, fingerprint, commandId, outputLocale });
}
export async function getDefinitionSaveCommand(projectId: string, commandId: string, outputLocale: Locale): Promise<DefinitionSaveResponse | null> {
  return invoke("get_definition_save_command", { projectId, commandId, outputLocale });
}

export async function sendAgentMessage(sessionId: string, turnId: string, model: string, reasoningEffort: string | null, serviceTier: string | null, content: string, outputLocale: Locale, permissionMode: AgentPermissionMode, images: string[] = [], imageOffsets: number[] = [], messageSource?: SessionMessageSource, messageTitle?: string, definitionTarget?: { planId: string; proposalEventId: string; fingerprint: string }, messageHumanInput?: PredefinedHumanInput): Promise<AgentTurnResult> {
  return invoke<AgentTurnResult>("send_agent_message", { definitionTarget, messageSource, messageTitle, messageHumanInput, sessionId, turnId, model, reasoningEffort, serviceTier, content, images, imageOffsets, outputLocale, permissionMode });
}

type SessionStart = {
  structured?: import("../types/structuredInput").StructuredInput;
  projectId: string;
  sessionSpace: SessionSpace;
  subject: SessionSubject | null;
  trigger: AgentTrigger;
  adapter: string | null;
  model: string | null;
  reasoningEffort: string | null;
  serviceTier: string | null;
  content: string;
  outputLocale: Locale;
  permissionMode: AgentPermissionMode;
  images: string[];
  imageOffsets: number[];
  turnId: string;
  contextChangeIds?: string[] | undefined;
  messageSource?: SessionMessageSource | undefined;
  messageTitle?: string | undefined;
  messageHumanInput?: PredefinedHumanInput | undefined;
  placement?: { kind: "exploration"; source: string; space: string; title: string };
};

export function startAndSendAgentMessage(input: SessionStart): Promise<Pick<AgentTurnResult, "session" | "eventCount">> {
  return invoke("start_and_send_agent_message", input);
}

export async function editInterruptedAgentMessage(sessionId: string, eventId: string, turnId: string, model: string, reasoningEffort: string | null, serviceTier: string | null, content: string, outputLocale: Locale, permissionMode: AgentPermissionMode): Promise<AgentTurnResult> {
  return invoke<AgentTurnResult>("edit_interrupted_agent_message", { sessionId, eventId, turnId, model, reasoningEffort, serviceTier, content, outputLocale, permissionMode });
}



export async function cancelAgentTurn(sessionId: string): Promise<void> {
  return invoke("cancel_agent_turn", { sessionId });
}

export async function archiveAgentSession(sessionId: string, expectedRevision: number): Promise<AgentSession> {
  return invoke<AgentSession>("archive_agent_session", { sessionId, expectedRevision, commandId: crypto.randomUUID() });
}

export async function deleteAgentSession(sessionId: string, expectedRevision: number): Promise<void> {
  return invoke<void>("delete_agent_session", { sessionId, expectedRevision, commandId: crypto.randomUUID() });
}

export { listAgentEvents, readAgentTurnEvents, readDefinitionMaterials, readDefinitionQualification, abandonDefinitionPlan, confirmInitiative, readInitiativeConfirmationProgress, readAgentMessageParts, readAgentContent } from "./agentHistory";

export async function listAgentTurns(sessionId: string): Promise<AgentTurn[]> {
  return invoke<AgentTurn[]>("list_agent_turns", { sessionId });
}

export async function markAgentSessionRead(sessionId: string, expectedRevision: number, readThroughSequence: number | null): Promise<AgentSession> {
  return invoke<AgentSession>("mark_agent_session_read", {
    sessionId,
    expectedRevision,
    readThroughSequence,
    commandId: crypto.randomUUID(),
  });
}

export async function inspectProjectGit(projectId: string): Promise<string[]> {
  return invoke<string[]>("inspect_project_git", { projectId });
}

export { inspectProjectOpenSpec, listProjectPrinciples, readProjectOpenSpecDocument } from "./projectCatalog";

export async function listProjectScenarioGuides(projectId: string): Promise<GuideRecord[]> {
  return invoke<GuideRecord[]>("list_project_scenario_guides", { projectId });
}

export async function createGuide(projectId: string, source: GuideSource, input: GuideDraftInput, changeId: string | null = null, requirementId: string | null = null): Promise<GuideRecord> {
  return invoke<GuideRecord>("create_guide", { projectId, changeId, requirementId, source, title: input.title, body: input.body });
}

export async function updateGuide(projectId: string, record: GuideRecord, input: GuideDraftInput, changeId: string | null = null, requirementId: string | null = null): Promise<GuideRecord> {
  return invoke<GuideRecord>("update_guide", { projectId, id: record.id, expectedRevision: record.revision, changeId, requirementId, title: input.title, body: input.body });
}

export async function acceptGuide(projectId: string, record: GuideRecord): Promise<GuideRecord> {
  return invoke<GuideRecord>("accept_guide", { projectId, id: record.id, expectedRevision: record.revision });
}

export async function deleteGuide(projectId: string, record: GuideRecord, changeId: string | null = null, requirementId: string | null = null): Promise<GuideRecord> {
  return invoke<GuideRecord>("delete_guide", { projectId, id: record.id, expectedRevision: record.revision, changeId, requirementId });
}

export async function createPrinciple(projectId: string, scope: "global" | "project", application: "base" | "optional", title: string, content: string): Promise<PrincipleRecord> {
  return invoke<PrincipleRecord>("create_principle", { projectId, scope, application, title, content });
}

export async function updatePrinciple(projectId: string, key: string, expectedRevision: number, scope: "global" | "project", application: "base" | "optional", title: string, content: string): Promise<PrincipleRecord> {
  return invoke<PrincipleRecord>("update_principle", { projectId, key, expectedRevision, scope, application, title, content });
}

export async function deletePrinciple(projectId: string, key: string, expectedRevision: number): Promise<PrincipleRecord> {
  return invoke<PrincipleRecord>("delete_principle", { projectId, key, expectedRevision });
}

export async function getNodeRuntimeStatus(): Promise<OpenSpecRuntimeStatus> {
  return invoke<OpenSpecRuntimeStatus>("get_node_runtime_status");
}

export async function probeOpenSpecRuntime(): Promise<OpenSpecRuntimeStatus> {
  return invoke<OpenSpecRuntimeStatus>("probe_openspec_runtime");
}

export async function selectNodeRuntime(command: string | null): Promise<OpenSpecRuntimeStatus> {
  return invoke<OpenSpecRuntimeStatus>("select_node_runtime", { command });
}

export async function chooseNodeRuntime(): Promise<OpenSpecRuntimeStatus | null> {
  return invoke<OpenSpecRuntimeStatus | null>("choose_node_runtime");
}

export async function initializeProjectOpenSpec(projectId: string, outputLocale: Locale, schema: string): Promise<OpenSpecInitResult> {
  return invoke<OpenSpecInitResult>("initialize_project_openspec", { projectId, outputLocale, schema });
}

export async function configureProjectOpenSpecSchema(projectId: string, schema: string): Promise<ProjectGovernanceSelection> {
  return invoke<ProjectGovernanceSelection>("configure_project_openspec_schema", { projectId, schema });
}

export async function readProjectOpenSpecGovernance(projectId: string): Promise<ProjectGovernanceSelection> {
  return invoke<ProjectGovernanceSelection>("read_project_openspec_governance", { projectId });
}

export async function uninstallProjectOpenSpec(projectId: string): Promise<OpenSpecUninstallResult> {
  return invoke<OpenSpecUninstallResult>("uninstall_project_openspec", { projectId, confirmation: true });
}

export async function pickProjectFolder(): Promise<string | null> {
  if (!isDesktopShellAvailable()) return null;
  return invoke<string | null>("pick_project_folder");
}

export async function inspectProjectIntake(sourcePath: string): Promise<ProjectIntakePlan> {
  return invoke<ProjectIntakePlan>("inspect_project_intake", { sourcePath });
}

export async function registerProject(sourcePath: string): Promise<Project> {
  return invoke<Project>("register_project", {
    sourcePath,
    consentConfirmed: true,
  });
}

export function closeProjectActivation(projectId: string, activationRequestId: string, requestId: string): Promise<PreparationSnapshot> {
  return invoke<PreparationSnapshot>("close_project_activation", { projectId, activationRequestId, requestId });
}

export function retryProjectActivationClose(projectId: string, activationRequestId: string, requestId: string): Promise<PreparationSnapshot> {
  return invoke<PreparationSnapshot>("retry_project_activation_close", { projectId, activationRequestId, requestId });
}

export async function rebindProject(projectId: string, sourcePath: string): Promise<Project> {
  return invoke<Project>("rebind_project", {
    projectId,
    sourcePath,
    consentConfirmed: true,
  });
}

export async function unregisterProject(projectId: string): Promise<Project> {
  return invoke<Project>("unregister_project", { projectId });
}

export async function revealProject(projectId: string): Promise<void> {
  return invoke("reveal_project", { projectId });
}

export function getAttemptPreparation(projectId: string, attemptId: string): Promise<WorkspacePreparationRun | null> {
  return invoke("get_attempt_preparation", { projectId, attemptId });
}

export function getWorkspacePreparation(projectId: string): Promise<WorkspacePreparationSettings> {
  return invoke<WorkspacePreparationSettings>("get_workspace_preparation", { projectId });
}
export function setWorkspacePreparation(projectId: string, command: string): Promise<WorkspacePreparationSettings> {
  return invoke<WorkspacePreparationSettings>("set_workspace_preparation", { projectId, command });
}

export async function getProjectRuntimeTargets(projectId: string): Promise<string[]> {
  return invoke<string[]>("get_project_runtime_targets", { projectId });
}
export async function setProjectRuntimeTargets(projectId: string, serviceIds: string[]): Promise<string[]> {
  return invoke<string[]>("set_project_runtime_targets", { projectId, serviceIds });
}
export async function getAttemptResourceMetrics(projectId: string, attemptId: string): Promise<import("../types/runtime").AttemptResourceMetrics | null> {
  return invoke("get_attempt_resource_metrics", { projectId, attemptId });
}

export async function ensureAgentModels(adapter: string): Promise<void> {
  return invoke<void>("ensure_agent_models", { adapter });
}

export async function refreshAgentModels(adapter: string): Promise<void> {
  return invoke<void>("refresh_agent_models", { adapter });
}

export type AgentModelParameters = { model: string; readOnly: boolean };

export async function loadAgentIntentModelParameters(adapter: string, model: string): Promise<AgentModelParameters> {
  return invoke<AgentModelParameters>("load_agent_intent_model_parameters", { adapter, model });
}

export async function loadAgentDraftModelParameters(
  projectId: string,
  adapter: string,
  draftId: string,
  permission: AgentPermissionMode,
  model: string,
  options?: { changeId?: string; contextChangeIds?: string[] },
): Promise<AgentModelParameters> {
  return invoke<AgentModelParameters>("load_agent_draft_model_parameters", { projectId, adapter, draftId, permission, model, ...options });
}

export function reviseRunningDefinition(change: Change, operation: "edit" | "discard" | "approve", expectedRevision: number, description: string | null, commandId: string): Promise<Change> {
  return invoke("revise_running_definition", { projectId: change.projectId, changeId: change.id, operation, expectedRevision, description, commandId, outputLocale: currentLocale() });
}

export async function getEvidenceOriginal(projectId: string, changeId: string, evidenceId: string): Promise<string> {
  return invoke<string>("get_evidence_original", { projectId, changeId, evidenceId });
}

export async function inspectAttemptWorkspaceUsage(projectId: string, attemptId: string): Promise<import("../types/runtime").AttemptWorkspaceUsage | null> {
  return invoke("inspect_attempt_workspace_usage", { projectId, attemptId });
}

export async function getChangeHistory(projectId: string, changeId: string, cursor: import("../types/history").HistoryCursor | null = null, limit = 30): Promise<import("../types/history").HistoryPage> {
  return invoke("get_change_history", { projectId, changeId, query: { limit, cursor } });
}

export async function getChangeHistoryDetail(projectId: string, changeId: string, eventId: string, historyVersion: number): Promise<import("../types/history").HistoryEvent> {
  return invoke("get_change_history_detail", { projectId, changeId, eventId, historyVersion });
}

export async function getChangeHistoryNodes(projectId: string, changeId: string, cursor: import("../types/history").HistoryNodeCursor | null = null, limit = 30): Promise<import("../types/history").HistoryNodePage> {
  return invoke("get_change_history_nodes", { projectId, changeId, query: { limit, cursor } });
}
export async function getChangeHistoryNodesById(projectId: string, changeId: string, historyVersion: number, nodeIds: string[]): Promise<import("../types/history").HistoryNodesById> {
  return invoke("get_change_history_nodes_by_id", { projectId, changeId, historyVersion, nodeIds });
}
export async function getChangeHistorySteps(projectId: string, changeId: string, historyVersion: number, nodeId: string, cursor: import("../types/history").HistoryStepCursor | null = null, limit = 30): Promise<import("../types/history").HistoryStepPage> {
  return invoke("get_change_history_steps", { projectId, changeId, query: { historyVersion, nodeId, limit, cursor } });
}
export async function getChangeHistoryMembers(projectId: string, changeId: string, historyVersion: number, target: import("../types/history").HistoryMemberTarget, cursor: import("../types/history").HistoryMemberCursor | null = null, limit = 30): Promise<import("../types/history").HistoryMemberPage> {
  return invoke("get_change_history_members", { projectId, changeId, query: { historyVersion, target, limit, cursor } });
}

export async function getAgentInteraction(sessionId: string, includeDefinitionProposals?: boolean): Promise<import("../types/agentInteraction").AgentInteractionRequest[]> {
  return invoke("get_agent_interaction", { sessionId, ...(includeDefinitionProposals === undefined ? {} : { includeDefinitionProposals }) });
}

export async function getAgentPermissionAttention(): Promise<import("../types/agentInteraction").PermissionAttention[]> {
  const result = await invoke<unknown>("get_agent_permission_attention");
  if (!Array.isArray(result)) throw new Error("Permission attention snapshot is unavailable");
  return result as import("../types/agentInteraction").PermissionAttention[];
}

export async function respondAgentInteraction(sessionId: string, requestId: string, response: import("../types/agentInteraction").AgentInteractionResponse): Promise<import("../types/session").SessionEvent | null> {
  return invoke("respond_agent_interaction", { sessionId, requestId, response });
}

export async function openAgentInteractionUrl(sessionId: string, requestId: string): Promise<void> {
  return invoke("open_agent_interaction_url", { sessionId, requestId });
}

export async function serviceBundleConfiguration(bundleId: string, action: "schema" | "template" | "templates" | "validate", configuration?: Record<string, unknown>, kind?: string): Promise<{availability?: "available"; bundle: import("../types/runtime").ServiceBundleReference; result: unknown} | {availability: "unavailable"; bundle: null; result: null}> {
  return invoke("service_bundle_configuration", {bundleId, action, configuration, kind});
}

export function queryChanges(projectId: string, query: ChangeListQuery): Promise<ChangeQueryPage> {
  return invoke<ChangeQueryPage>("query_changes", { projectId, query, ...(query.stage ? { deferCounts: true } : {}) });
}

export async function getChangeSummary(projectId: string, changeId: string) {
  const { change } = await getChangeProjection(projectId, changeId);
  return { ...change, hasDescription: Boolean(change.description.trim()) };
}

export function getChangeNavigationSummary(projectId: string, changeId: string): Promise<Pick<ChangeSummary, "projectId" | "id" | "title" | "stage" | "revision">> {
  return invoke("get_change_navigation_summary", { projectId, changeId });
}

export function getChangeQueryMatches(projectId: string, changeIds: string[], queries: ChangeListQuery[]): Promise<string[][]> {
  return invoke("get_change_query_matches", { projectId, changeIds, queries });
}

export function getSessionNavigationProjection(projectId: string, sessionId: string): Promise<import("../types/projection").SessionProjection> {
  return invoke("get_session_navigation_projection", { projectId, sessionId });
}

export async function listEvidenceReviews(projectId: string, changeId: string, cursor?: string | null): Promise<EvidenceReviewPage> {
  return invoke<EvidenceReviewPage>("list_evidence_reviews", { projectId, changeId, cursor: cursor ?? null });
}

export async function getEvidenceReview(projectId: string, changeId: string, reviewSessionId: string): Promise<EvidenceReviewDetail> {
  return invoke<EvidenceReviewDetail>("get_evidence_review", { projectId, changeId, reviewSessionId });
}

export async function recoverEvidenceReview(projectId: string, changeId: string, reviewSessionId: string): Promise<{ status: "settled" | "resultSaved" }> {
  return invoke<{ status: "settled" | "resultSaved" }>("recover_evidence_review", { projectId, changeId, reviewSessionId });
}

export function processSessionInteraction(projectId: string, requestId: string, response: import("../types/agentInteraction").AgentInteractionResponse | null, continueSession: boolean, outputLocale: import("../i18n/locales").Locale): Promise<{ processed: boolean; sourceSessionId: string | null; event: import("../types/session").SessionEvent | null; continuation: { commandId: string; turnId: string | null; error: unknown } | null }> {
  return invoke("process_session_interaction", { projectId, requestId, response, continueSession, outputLocale });
}

export function queryChangeCounts(projectId: string, queries: ChangeListQuery[]): Promise<import("../types/changeQuery").ChangeCountProjection[]> {
  return invoke("query_change_counts", { projectId, queries });
}

export function readChangeSummaries(projectId: string, changeIds: string[]): Promise<import("../types/projection").BoardCard[]> {
  return invoke("read_change_summaries", { projectId, changeIds });
}

export function readReadyRequirementSummaries(projectId: string, changeIds: string[]): Promise<import("../types/projection").ChangeRequirementSummary[]> {
  return invoke("read_ready_requirement_summaries", { projectId, changeIds });
}

export function getChangeSummarySyncRevisions(projectIds: string[]): Promise<{ projectId: string; revision: number }[]> {
  return invoke("get_change_summary_sync_revisions", { projectIds });
}


export { getWorkRoundControl, getWorkRoundProjection, setWorkRoundPlayback, type WorkflowControl, type WorkRoundProjection } from "./workRound";
