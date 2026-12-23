import { useId, useState } from "react";
import type { AgentConfiguration, CustomAgentDefinition } from "../../types/session";
import type { Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { reloadAgentConfigurationAfterFailure, setAgentConfiguration } from "./useApplicationAgents";
import { setCustomAgents } from "../../lib/desktop";
import { reportError } from "../../lib/errorReporting";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import "./CustomAgentsDialog.scss";

type Draft = { editing: boolean; id: string; name: string; program: string; args: string; env: string };

function customAgentFromDraft(draft: Draft | null): CustomAgentDefinition | null {
  if (!draft) return null;
  const id = draft.id.trim();
  const name = draft.name.trim();
  const program = draft.program.trim();
  if (!id || !name || !program) return null;
  const env: Record<string, string> = {};
  for (const line of draft.env.split("\n").map((value) => value.trim()).filter(Boolean)) {
    const separator = line.indexOf("=");
    if (separator > 0) env[line.slice(0, separator).trim()] = line.slice(separator + 1).trim();
  }
  return {
    id,
    name,
    program,
    args: draft.args.split("\n").map((value) => value.trim()).filter(Boolean),
    env,
  };
}

function sameAgent(a: CustomAgentDefinition | undefined, b: CustomAgentDefinition | undefined) {
  if (!a || !b) return a === b;
  return a.name === b.name && a.program === b.program
    && a.args.length === b.args.length && a.args.every((arg, index) => arg === b.args[index])
    && Object.keys(a.env).length === Object.keys(b.env).length
    && Object.entries(a.env).every(([key, value]) => b.env[key] === value);
}

export function CustomAgentsDialog({ projectId, configuration, t, onClose }: {
  projectId?: string | undefined;
  configuration: AgentConfiguration | null;
  t: Translation;
  onClose: () => void;
}) {
  const titleId = useId();
  const [basis, setBasis] = useState(configuration);
  const customAgents = basis?.customAgents ?? [];
  const [draft, setDraft] = useState<Draft | null>(null);
  useUnsavedDraft(projectId, "custom-agents-draft", draft !== null);
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<{ error: unknown; additionalDiagnostics?: unknown[] } | null>(null);
  const [conflict, setConflict] = useState(false);
  async function save(next: CustomAgentDefinition[]) {
    if (busy) return;
    setBusy(true);

    try {
      if (!basis?.revision) { reportError(new Error(t.unknownError)); return; }
      const saved = await setCustomAgents(next, basis.revision);
      setAgentConfiguration(saved);
      setBasis(saved);
      setDraft(null);
      setFailure(null);
    } catch (error) {
      setFailure({ error });
      try {
        const current = await reloadAgentConfigurationAfterFailure();
        if (!current) return;
        setBasis(current);
        if (draft) {
          const matches = (agent: CustomAgentDefinition) => agent.id === draft.id.trim();
          const actual = current.customAgents.find(matches);
          setConflict(!sameAgent(actual, customAgents.find(matches)) && !sameAgent(actual, next.find(matches)));
        }
      } catch (readError) {
        setFailure({ error, additionalDiagnostics: [readError] });
      }
    } finally {
      setBusy(false);
    }
  }
  return <Dialog className="custom-agents-dialog" labelledBy={titleId} busy={busy} dismissOnBackdrop={false}
    onClose={() => { if (!busy && !draft) onClose(); }}>
    <section className="custom-agents-dialog__surface">
      <header>
        <h2 id={titleId}>{t.customAgents}</h2>
        <DialogCloseButton label={t.close} onClick={onClose} disabled={busy} />
      </header>
      <DialogBody>
        <p className="custom-agents-dialog__hint">{t.customAgentHint}</p>
        {failure && <ErrorProjection {...failure} title={t.errorTitle} fallback={t.unknownError} compact />}
        {conflict && <p role="status">{t.customAgentConflict}</p>}
        {customAgents.length === 0
          ? <p className="custom-agents-dialog__empty">{t.customAgentEmpty}</p>
          : <ul className="custom-agents-dialog__list">
            {customAgents.map((custom) => <li key={custom.id}>
              <div><strong>{custom.name}</strong><code>{custom.args.length > 0 ? `${custom.program} ${custom.args.join(" ")}` : custom.program}</code></div>
              <ActionButton purpose="manage" disabled={busy || draft !== null} onClick={() => setDraft({
                ...custom, editing: true, args: custom.args.join("\n"),
                env: Object.entries(custom.env).map(([name, value]) => `${name}=${value}`).join("\n"),
              })}>{t.edit}</ActionButton>
              <ActionButton purpose="destructive" disabled={busy || draft !== null} onClick={() => void save(customAgents.filter((candidate) => candidate.id !== custom.id))}>{t.customAgentRemove}</ActionButton>
            </li>)}
          </ul>}
        {draft === null
          ? <ActionButton purpose="manage" disabled={busy} onClick={() => setDraft({ editing: false, id: "", name: "", program: "", args: "", env: "" })}>{t.customAgentAdd}</ActionButton>
          : <div className="custom-agents-dialog__editor">
            <label><span>{t.customAgentId}</span><input readOnly={draft.editing} value={draft.id} onChange={(event) => setDraft({ ...draft, id: event.target.value })} /></label>
            <label><span>{t.customAgentName}</span><input value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} /></label>
            <label><span>{t.customAgentProgram}</span><input value={draft.program} onChange={(event) => setDraft({ ...draft, program: event.target.value })} /></label>
            <label><span>{t.customAgentArgs}</span><textarea rows={3} value={draft.args} onChange={(event) => setDraft({ ...draft, args: event.target.value })} /></label>
            <label><span>{t.customAgentEnv}</span><textarea rows={3} value={draft.env} onChange={(event) => setDraft({ ...draft, env: event.target.value })} /></label>
            <EditDecisionGroup confirmLabel={t.save} cancelLabel={t.cancel} busy={busy} confirmDisabled={conflict || customAgentFromDraft(draft) === null}
              onConfirm={() => { const next = customAgentFromDraft(draft); if (next) void save([...customAgents.filter((candidate) => candidate.id !== next.id), next]); }}
              onCancel={() => { setDraft(null); setConflict(false); setFailure(null); }} />
          </div>}
      </DialogBody>
    </section>
  </Dialog>;
}
