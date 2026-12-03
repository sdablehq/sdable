import { useRef } from "react";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { isDesktopShellAvailable } from "../../lib/desktop";
import { useLocale } from "../../i18n";
import { useTheme } from "../../preferences/theme";
import { useApplicationAgents } from "../settings/useApplicationAgents";
import { useAgentIntents } from "../settings/useAgentIntents";

export function useProjectApplicationState() {
  const { locale, setLocale, t } = useLocale();
  const { theme, setTheme, appearanceSettings } = useTheme();
  const desktop = isDesktopShellAvailable();
  const projects = useApplicationStore(data => data.projects);
  const runtime = useApplicationStore(data => data.runtime);
  const runtimeHistorical = useApplicationStore(data => data.runtimeHistorical);
  const runtimeRefreshing = useApplicationStore(data => data.runtimeRefreshing);
  const runtimeBusy = useApplicationStore(data => data.runtimeBusy);
  const runtimeSettingsError = useApplicationStore(data => data.runtimeSettingsError);
  const runtimeRequestRevision = useRef(0);
  const {
    agentConfiguration, agentMetadata, agentProbes, agentModels, agentCatalogHistorical,
    agentCatalogReadError, agentSettingsError, refreshAgentConfiguration, refreshAgentCatalog,
  } = useApplicationAgents({ desktop, unknownError: t.unknownError });
  const intentState = useAgentIntents(desktop, agentMetadata, t.unknownError);
  return {
    locale,
    setLocale,
    t,
    theme,
    setTheme,
    appearanceSettings,
    projects,
    runtime,
    intentState,
    agentProbes,
    agentConfiguration,
    refreshAgentConfiguration,
    agentMetadata,
    agentCatalogHistorical,
    agentCatalogReadError,
    agentModels,
    agentSettingsError,
    runtimeRefreshing,
    runtimeBusy,
    runtimeSettingsError,
    runtimeHistorical,
    runtimeRequestRevision,
    desktop,
    refreshAgentCatalog,
  };
}
