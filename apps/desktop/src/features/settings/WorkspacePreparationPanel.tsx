import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import { useEffect, useRef, useState } from "react";
import { useStore } from "zustand";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import { useProjectScope } from "../../state/project/useProjectStore";
import { idleConfigurationOperation, readWorkspaceConfiguration, saveWorkspaceConfiguration } from "../../state/project/serviceConfiguration";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import "./WorkspacePreparationPanel.scss";

type Props = { projectId: string; t: Translation; onReadyChange?: (ready: boolean, command: string) => void };

export function WorkspacePreparationPanel(props: Props) {
  return <WorkspacePreparationEditor key={props.projectId} {...props} />;
}
function WorkspacePreparationEditor({ projectId, t, onReadyChange }: Props) {
  const scope = useProjectScope(projectId);
  const read = useStore(scope.store, data => data.configuration.workspace);
  const operation = useStore(scope.store, data => data.configuration.operations.workspace ?? idleConfigurationOperation);
  const settings = read.value;
  const [command, setCommand] = useState<string | null>(null);
  const [localError, setLocalError] = useState<ApplicationCommandError | null>(null);
  const generation = useRef(0);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; generation.current++; }; }, []);
  const text = command ?? settings?.command ?? "";
  const saving = operation.pending;
  const failure = localError ?? operation.error ?? read.error;
  const error = failure == null ? null : toAppResponseError(failure, t.unknownError);
  const dirty = settings !== null && text !== settings.command;
  useUnsavedDraft(projectId, "workspace-preparation-draft", dirty);
  useEffect(() => { void readWorkspaceConfiguration(scope); }, [scope]);
  useEffect(() => { onReadyChange?.(settings !== null && !dirty && !saving && !error, settings?.command ?? ""); }, [settings, dirty, saving, error, onReadyChange]);
  async function refresh() {
    const current = ++generation.current;
    await readWorkspaceConfiguration(scope, true);
    if (mounted.current && current === generation.current && !scope.store.getState().configuration.workspace.error) { setCommand(null); setLocalError(null); }
  }
  async function save() {
    const current = ++generation.current;
    setLocalError(null);
    try {
      const value = await saveWorkspaceConfiguration(scope, text);
      if (mounted.current && current === generation.current) setCommand(value.command);
    } catch (reason) {
      if (mounted.current && current === generation.current) setLocalError(toAppResponseError(reason, t.unknownError));
    }
  }
  return <section className="workspace-preparation-panel" aria-busy={saving || read.loading}>
    <header><div className="refresh-region-heading"><h2>{t.workspacePreparationTitle}</h2><IconButton purpose="assist" label={t.workspacePreparationRefresh} disabled={saving || read.loading || dirty} onClick={() => void refresh()}><RefreshIcon size={14} aria-hidden="true" /></IconButton></div><p className="settings-section-description">{t.workspacePreparationDescription}</p></header>
    <label className="stage-prompt-card"><strong className="settings-field-label">{t.workspacePreparationCommand}</strong><textarea rows={5} spellCheck={false} value={text} disabled={!settings || saving} placeholder={t.workspacePreparationPlaceholder} onChange={(event) => { generation.current++; setCommand(event.target.value); setLocalError(null); }} /></label>
    <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle} />
    <footer><ActionButton purpose="manage" busy={saving} busyLabel={t.savingPrompt} disabled={!settings || !dirty} onClick={() => void save()}>{t.workspacePreparationSave}</ActionButton>{settings && !dirty && <span className="settings-supporting" role="status">{settings.command ? t.workspacePreparationSaved : t.workspacePreparationSkip}</span>}</footer>
  </section>;
}
