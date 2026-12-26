import { createStore } from "zustand/vanilla";
import type { Project } from "../../types/project";
import type { AgentConfiguration, AgentMetadataCache } from "../../types/session";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { PreviewBundleStatus, TiltStatus } from "../../types/runtime";
import type { ApplicationCommandError, AppResponse } from "../../lib/errors";
import type { ApplicationConfiguration } from "../../types/applicationConfiguration";
import type { IntentProjection } from "../../types/agentIntent";
import type { PermissionAttention } from "../../types/agentInteraction";
import type { PreparationSnapshot } from "../../types/storage";
import type { StartupDiagnostic } from "../../types/startup";
import type { AppExitRequest } from "../../types/appExit";
import type { Locale } from "../../i18n/locales";
import { type StoredPreferences, type WriteTarget } from "../../preferences/themeStorage";
import type { Appearance } from "../../preferences/appearance";
import type { BundleConfigurationRead } from "./bundleConfiguration";

export type ApplicationUpdate<T> = T | ((current: T) => T);
export type AppliedPreferences = StoredPreferences & {
  storageError: "read" | "write" | null;
  pendingWrite: WriteTarget | null;
  pendingAppearancePatch: Partial<Appearance> | null;
};
export type UpdateConfirmation = { operationId: string; revision: number; scopeDigest: string; agentTurnCount: number; processCount: number; previewCount: number; projectCount: number };
export type UpdateStatus = {
  phase: string; disabledReason: string | null; version: string | null; downloaded: number; total: number | null;
  error: AppResponse | null; confirmation: UpdateConfirmation | null;
  check: { phase: string; version: string | null; notes?: string | null; error: AppResponse | null };
};
export type BundleOperation = { id: string; operation: "install" | "upgrade" | "uninstall" | "cleanup" | "check" };
export type ApplicationAgentOperation = "checking" | "installing" | "refreshing" | "configuration" | "connect" | "login" | "credentials" | "models";
export type NativePermissions = Record<"accessibility" | "screenRecording", boolean> & { checks: import("../../types/checks").CheckItem[] };

export type VoiceModelState =
  | { phase: import("../../lib/dictation").ModelStatus | "checking" | "removing" | "failed" | "downloadFailed" | "updateFailed" | "removeFailed" }
  | { phase: "downloading"; id: string; percent: number };

export type ApplicationData = {
  voiceModel: VoiceModelState | null;
  projects: Project[];
  projectOperations: Record<string, { pending: boolean; error: unknown; receipt: Project | null }>;
  agentConfiguration: AgentConfiguration | null;
  agentCatalog: AgentMetadataCache;
  agentFeedback: {
    catalogHistorical: boolean; catalogReadError: ApplicationCommandError | null;
    settingsError: string | ApplicationCommandError | null;
    operations: Record<string, ApplicationAgentOperation | undefined>;
    connectorChecks: Record<string, boolean>;
  };
  runtime: OpenSpecRuntimeStatus | null;
  runtimeHistorical: boolean;
  runtimeRefreshing: boolean;
  runtimeBusy: boolean;
  runtimeSettingsError: string | ApplicationCommandError | null;
  preparation: {
    application: PreparationSnapshot | null; projects: Record<string, PreparationSnapshot>;
    readErrors: Record<string, unknown>; actionErrors: Record<string, unknown>;
  };
  diagnostics: StartupDiagnostic[];
  configuration: { value: ApplicationConfiguration | null; error: ApplicationCommandError | null };
  intents: { projection: IntentProjection | null; error: ApplicationCommandError | null; readError: ApplicationCommandError | null; saving: boolean };
  permissionAttention: { items: PermissionAttention[]; error: unknown | null };
  bundles: { items: PreviewBundleStatus[]; loading: boolean; error: ApplicationCommandError | null; usageKnown: boolean; revision: number; operations: Record<string, BundleOperation> };
  bundleConfiguration: Record<string, BundleConfigurationRead>;
  tilt: { status: TiltStatus | null; busy: "check" | "install" | "uninstall" | null; error: ApplicationCommandError | null; readError: ApplicationCommandError | null; historical: boolean };
  nativePermissions: { value: NativePermissions | null; error: ApplicationCommandError | null; historical: boolean; reading: boolean; requesting: boolean };
  preferences: AppliedPreferences | null;
  locale: Locale | null;
  sidebarUnavailable: boolean;
  exit: {
    request: AppExitRequest | null; submittingRequestId: string | null;
    error: { requestId: string; error: string | ApplicationCommandError } | null;
  };
  updateClose: AppExitRequest | null;
  update: { status: UpdateStatus; error: ApplicationCommandError | null; pending: boolean; loaded: boolean; checkPending: boolean };
};

export function createApplicationStore() {
  return createStore<ApplicationData>(() => ({
    voiceModel: null,
    projects: [], projectOperations: {}, agentConfiguration: null, agentCatalog: { configurationRevision: "", entries: {}, definitions: [] },
    agentFeedback: { catalogHistorical: false, catalogReadError: null, settingsError: null, operations: {}, connectorChecks: {} },
    runtime: null, runtimeHistorical: false, runtimeRefreshing: false, runtimeBusy: false, runtimeSettingsError: null,
    preparation: { application: null, projects: {}, readErrors: {}, actionErrors: {} },
    diagnostics: [], configuration: { value: null, error: null },
    intents: { projection: null, error: null, readError: null, saving: false }, permissionAttention: { items: [], error: null },
    bundles: { items: [], loading: true, error: null, usageKnown: false, revision: 0, operations: {} },
    bundleConfiguration: {},
    tilt: { status: null, busy: null, error: null, readError: null, historical: false },
    nativePermissions: { value: null, error: null, historical: false, reading: false, requesting: false },
    preferences: null, locale: null, sidebarUnavailable: false, exit: { request: null, submittingRequestId: null, error: null }, updateClose: null,
    update: { status: { phase: "", disabledReason: null, version: null, downloaded: 0, total: null, error: null, confirmation: null, check: { phase: "", version: null, error: null } }, error: null, pending: false, loaded: false, checkPending: false },
  }));
}
export const applicationStore = createApplicationStore();

function resolve<T>(value: ApplicationUpdate<T>, current: T): T {
  return typeof value === "function" ? (value as (current: T) => T)(current) : value;
}
export function updateApplicationProjects(value: ApplicationUpdate<Project[]>) {
  applicationStore.setState(current => ({ projects: resolve(value, current.projects) }));
}
export function publishApplicationRuntime(value: ApplicationUpdate<OpenSpecRuntimeStatus | null>) {
  applicationStore.setState(current => ({ runtime: resolve(value, current.runtime), runtimeHistorical: false, runtimeSettingsError: null }));
}
export function publishRuntimeFeedback(value: { historical?: boolean; refreshing?: boolean; busy?: boolean; error?: string | ApplicationCommandError | null }) {
  applicationStore.setState(current => ({
    runtimeHistorical: value.historical ?? current.runtimeHistorical,
    runtimeRefreshing: value.refreshing ?? current.runtimeRefreshing,
    runtimeBusy: value.busy ?? current.runtimeBusy,
    runtimeSettingsError: value.error === undefined ? current.runtimeSettingsError : value.error,
  }));
}
