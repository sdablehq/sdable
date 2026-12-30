import { useId, useState } from "react";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { setAgentLaunchSettings } from "../../lib/desktop";
import type { Translation } from "../../i18n/locales";
import type { AgentConfiguration, AgentLaunchSettings } from "../../types/session";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import { editableLines, readLines } from "./CustomAgentsDialog";
import { reloadAgentConfigurationAfterFailure, setAgentConfiguration } from "./useApplicationAgents";

const empty: AgentLaunchSettings = {
  disabled: false, program: null, args: [], env: {}, restrictEnvironment: false, profiles: {}, selectedProfile: null,
};

function pairs(lines: string[]) {
  const result = new Map<string, string>();
  for (const line of lines) {
    if (!line) continue;
    const at = line.indexOf("=");
    const key = line.slice(0, at);
    if (at < 1 || result.has(key)) return null;
    result.set(key, line.slice(at + 1));
  }
  return Object.fromEntries(result);
}

function encode(values: Record<string, string>) {
  return Object.entries(values).map(([key, value]) => key + "=" + value);
}

export function AgentLaunchSettingsDialog({ adapter, name, configuration, projectId, t, connected, onClose }: {
  adapter: string; name: string; configuration: AgentConfiguration; projectId?: string | undefined;
  t: Translation; connected: boolean; onClose: () => void;
}) {
  const id = useId();
  const [basis] = useState(configuration);
  const saved = basis.launchSettings?.[adapter] ?? empty;
  const [draft, setDraft] = useState(saved);
  const [args, setArgs] = useState(() => editableLines(saved.args));
  const [environment, setEnvironment] = useState(() => editableLines(encode(saved.env)));
  const [accounts, setAccounts] = useState(() => encode(saved.profiles).join("\n"));
  const [failure, setFailure] = useState<unknown>(null);
  const [busy, setBusy] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const cli = ["codex", "claude", "opencode"].includes(adapter);
  const profiles = pairs(accounts.split("\n"));
  const argv = readLines(args);
  const lines = readLines(environment);
  const env = lines && pairs(lines);
  const conflict = configuration.revision !== basis.revision;
  const valid = profiles && env && argv && (!draft.selectedProfile || Object.hasOwn(profiles, draft.selectedProfile));
  useUnsavedDraft(projectId, "agent-launch-settings", true);

  async function save() {
    if (!basis.revision || conflict || !profiles || !env || !argv || !valid || busy) return;
    if (connected && !confirm) { setConfirm(true); return; }
    setBusy(true);
    try {
      const next = await setAgentLaunchSettings(adapter, { ...draft, profiles, args: argv, env }, basis.revision);
      setAgentConfiguration(next);
      onClose();
    } catch (error) {
      setConfirm(false);
      setFailure(error);
      await reloadAgentConfigurationAfterFailure().catch(setFailure);
    } finally {
      setBusy(false);
    }
  }

  return <Dialog labelledBy={id} busy={busy} dismissOnBackdrop={false} onClose={() => { if (!busy) onClose(); }}>
    <section className="custom-agents-dialog__surface">
      <header><h2 id={id}>{name} · {t.agentLaunchSettings}</h2>
        <DialogCloseButton label={t.close} disabled={busy} onClick={onClose} /></header>
      <DialogBody>
        {failure != null && <ErrorProjection error={failure} title={t.errorTitle} fallback={t.unknownError} compact />}
        {conflict && <p role="alert">{t.customAgentConflict}</p>}
        {confirm ? <p>{t.agentSelectionConfirmDescription}</p> : <div className="custom-agents-dialog__editor" inert={busy || undefined}>
          <label className="agent-launch-switch"><input type="checkbox" checked={!draft.disabled}
            onChange={event => setDraft({ ...draft, disabled: !event.target.checked })} />{t.agentEnabled}</label>
          {cli && <>
            <p className="custom-agents-dialog__hint">{t.agentCliHint}</p>
            {adapter === "codex" && <p className="custom-agents-dialog__hint">{t.agentCliScope}</p>}
            <label>{t.customAgentProgram}<input value={draft.program ?? ""} onChange={event => setDraft({ ...draft, program: event.target.value || null })} /></label>
            <label>{args.json ? t.customAgentArgsJson : t.customAgentArgs}
              <textarea rows={2} value={args.text} onChange={event => setArgs({ ...args, text: event.target.value })} /></label>
            <label className="agent-launch-switch"><input type="checkbox" checked={draft.restrictEnvironment}
              onChange={event => setDraft({ ...draft, restrictEnvironment: event.target.checked })} />{t.agentLimitedEnvironment}</label>
            <label>{environment.json ? t.customAgentEnvJson : t.customAgentEnv}
              <textarea rows={2} value={environment.text} onChange={event => setEnvironment({ ...environment, text: event.target.value })} /></label>
            <label>{t.agentProfile} · {adapter === "codex" ? "CODEX_HOME" : adapter === "claude" ? "CLAUDE_CONFIG_DIR" : "XDG_DATA_HOME"}
              <textarea rows={2} value={accounts} onChange={event => setAccounts(event.target.value)} /></label>
            <p className="custom-agents-dialog__hint">{t.agentProfileHint}</p>
            <label>{t.agentProfile}
              <select value={draft.selectedProfile ?? ""} onChange={event => setDraft({ ...draft, selectedProfile: event.target.value || null })}>
                <option value="">{t.agentProfileDefault}</option>
                {draft.selectedProfile && !Object.hasOwn(profiles ?? {}, draft.selectedProfile) &&
                  <option disabled value={draft.selectedProfile}>{draft.selectedProfile} · {t.agentDisabled}</option>}
                {Object.keys(profiles ?? {}).map(key => <option key={key} value={key}>{key}</option>)}
              </select>
            </label>
            {!argv || !lines ? <span role="alert">{t.customAgentInvalidArray}</span>
              : !env || !profiles ? <span role="alert">{t.customAgentInvalidEnv}</span> : null}
          </>}
        </div>}
        <EditDecisionGroup confirmLabel={confirm ? t.agentSelectionConfirm : t.save} cancelLabel={t.cancel} busy={busy}
          confirmDisabled={conflict || !valid || !basis.revision} onConfirm={() => void save()}
          onCancel={() => confirm ? setConfirm(false) : onClose()} />
      </DialogBody>
    </section>
  </Dialog>;
}
