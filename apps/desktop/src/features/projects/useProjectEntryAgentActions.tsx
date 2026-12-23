import { useEffect, type Dispatch, type SetStateAction } from "react";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { isNotAdmitted } from "../../lib/lifecycleResult";
import { canOpenAgentInput } from "../../components/agent/agentCatalog";
import { listen } from "../../lib/events";
import { resolveAgentModelSelection } from "../../components/agent/AgentModelSelection";
import { refreshAgentModels, openAgentAuthConfiguration, prepareAgentTarget, removeAgentApiKey, runAgentLogin, saveAgentApiKey, setAgentAuthenticationSelection, useCodexAppExecutable, useSystemAgentExecutable } from "../../lib/desktop";
import { isAgentConnectionFailure } from "../../lib/errorReporting";
import { toAppResponseError } from "../../lib/errors";
import type { AgentConfiguration } from "../../types/session";
import type { Translation } from "../../i18n/locales";
import type { ChatSurfaceState } from "../../state/workspace/workspaceStore";
import { applicationStore } from "../../state/application/applicationStore";
import { refreshRegisteredProjects } from "../../state/application/projectRegistry";
import { runApplicationAgentOperation } from "../../state/application/agentOperations";
import { refreshAgentCatalog, refreshAgentConfiguration, reloadAgentConfigurationAfterFailure, selectAgentModels, setAgentConfiguration, setAgentSettingsError, useApplicationAgents } from "../settings/useApplicationAgents";

export type ProjectEntryAgentActionScope = {
  desktop: boolean;
  settingsOpen: boolean;
  t: Pick<Translation, "unknownError">;
  setChatSurface: Dispatch<SetStateAction<ChatSurfaceState>>;
};

export function useProjectEntryAgentActions(scope: ProjectEntryAgentActionScope) {
  const { t, setChatSurface, settingsOpen, desktop } = scope;
  const { agentMetadata } = useApplicationAgents({ desktop, unknownError: t.unknownError });

  async function retryAgentModels(adapter: string) {
    await runApplicationAgentOperation(adapter, "models", async () => {
      const previousError = applicationStore.getState().agentFeedback.settingsError;
      try {
        await refreshAgentModels(adapter);
        setAgentSettingsError(current => current === previousError ? null : current);
      } catch (reason) {
        if (!isNotAdmitted(reason)) {
          const error = toAppResponseError(reason, t.unknownError);
          await refreshAgentCatalog().catch(() => undefined);
          if (!isNotAdmitted(error) && isAgentConnectionFailure(error.data)) return;
          const diagnostic = applicationStore.getState().agentCatalog.modelDiscoveryDiagnostics?.[adapter];
          const projected = diagnostic && toAppResponseError(diagnostic, t.unknownError);
          if (!isNotAdmitted(error) && (!projected || isNotAdmitted(projected)
            || !error.diagnostic.errorId || projected.diagnostic.errorId !== error.diagnostic.errorId)) {
            setAgentSettingsError(error);
          }
          return;
        }
      }
      await refreshAgentCatalog().catch(() => undefined);
    });
  }
  async function changeConfiguration(adapter: string, operation: "configuration" | "credentials", write: () => Promise<AgentConfiguration>) {
    return await runApplicationAgentOperation(adapter, operation, async () => {
      let saved: AgentConfiguration;
      try {
        saved = await write();
      } catch (error) {
        await reloadAgentConfigurationAfterFailure().catch(reason => setAgentSettingsError(toAppResponseError(reason, t.unknownError)));
        throw error;
      }
      const previous = applicationStore.getState().agentConfiguration?.revision;
      setAgentConfiguration(saved);
      if (saved.revision === previous) await refreshAgentCatalog().catch(setAgentSettingsError);
      return true;
    }) ?? false;
  }
  async function resetAgentExecutable(adapter: string) {
    await changeConfiguration(adapter, "configuration", () => useSystemAgentExecutable(adapter));
  }
  async function connectAgent(adapter: string) {
    try {
      await runApplicationAgentOperation(adapter, "connect", async () => {
        try { await prepareAgentTarget(adapter); await refreshAgentCatalog(); }
        catch { await refreshAgentCatalog().catch(() => undefined); }
      });
    } catch {  }
  }
  async function openAgentLogin(adapter: string) {
    return runApplicationAgentOperation(adapter, "login", async () => {
      try {
        const status = await runAgentLogin(adapter);
        await refreshAgentCatalog();
        return status;
      } catch {
        if (agentMetadata.definitions.find(item => item.adapter === adapter)?.refreshAfterLoginFailure) await refreshAgentCatalog().catch(() => undefined);
        return null;
      }
    });
  }
  async function openAgentCredentialConfiguration(adapter: string) {
    try { await runApplicationAgentOperation(adapter, "credentials", () => openAgentAuthConfiguration(adapter)); }
    catch {  }
  }
  async function selectCodexAppRuntime() {
    await changeConfiguration("codex", "configuration", useCodexAppExecutable);
  }
  async function saveApiKey(adapter: string, apiKey: string) {
    return changeConfiguration(adapter, "credentials", () => saveAgentApiKey(adapter, apiKey));
  }
  async function changeAgentAuthentication(adapter: string, authenticationId: string) {
    await changeConfiguration(adapter, "configuration", () => setAgentAuthenticationSelection(adapter, authenticationId));
  }
  async function removeApiKey(adapter: string) {
    return changeConfiguration(adapter, "credentials", () => removeAgentApiKey(adapter));
  }
  function changePendingSessionAgent(adapter: string) {
    const catalog = applicationStore.getState().agentCatalog;
    if (!canOpenAgentInput(catalog, adapter)) return;
    const selection = resolveAgentModelSelection(selectAgentModels(catalog)[adapter], "", null, null);
    setChatSurface(surface => surface.kind === "draft"
      ? { ...surface, draft: { ...surface.draft, adapter, model: selection.model, reasoningEffort: selection.reasoningEffort, serviceTier: selection.serviceTier } }
      : surface);
  }

  useEffect(() => {
    if (!desktop) return;
    let active = true;
    void refreshRegisteredProjects().catch(() => undefined);
    void refreshAgentConfiguration().catch(reason => setAgentSettingsError(toAppResponseError(reason, t.unknownError)));
    let unlisten: (() => void) | undefined;
    const read = () => refreshAgentCatalog();
    void listen("sdable-agent-catalog-changed", () => { if (active) void read().catch(() => undefined); })
      .then(stop => { if (!active) { stop(); return; } unlisten = stop; return read(); })
      .catch(reason => { if (active) setAgentSettingsError(toAppResponseError(reason, t.unknownError)); });
    return () => { active = false; unlisten?.(); };
  }, [desktop, t.unknownError]);

  useEffect(() => {
    if (!settingsOpen || !desktop) return;
    void refreshAgentConfiguration().then(() => refreshAgentCatalog())
      .catch(reason => setAgentSettingsError(toAppResponseError(reason, t.unknownError)));
  }, [settingsOpen, desktop, t.unknownError]);

  useEffect(() => {
    if (!desktop || !settingsOpen) return;
    let active = true;
    const stops: (() => void)[] = [];
    const refresh = () => {
      if (active && !ordinaryProjectionReadsPaused()) void refreshAgentCatalog().catch(() => undefined);
    };
    const retain = (stop: () => void) => { if (active) stops.push(stop); else stop(); };
    void Promise.all([
      listen("sdable-agent-turn-started", refresh).then(retain),
      listen("sdable-agent-catalog-activity-changed", refresh).then(retain),
    ]).then(refresh, refresh);
    stops.push(subscribeReadAdmission(refresh));
    const onVisible = () => { if (document.visibilityState === "visible") refresh(); };
    document.addEventListener("visibilitychange", onVisible);
    return () => {
      active = false;
      document.removeEventListener("visibilitychange", onVisible);
      for (const stop of stops) stop();
    };
  }, [desktop, settingsOpen]);

  return { retryAgentModels, resetAgentExecutable, connectAgent, openAgentLogin, openAgentCredentialConfiguration, selectCodexAppRuntime, saveApiKey, changeAgentAuthentication, removeApiKey, changePendingSessionAgent };
}
