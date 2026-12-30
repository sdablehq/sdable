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

type Lines = { text: string; json: boolean };
type Draft = { editing: boolean; id: string; name: string; program: string; args: Lines; env: Lines };

export function editableLines(values: string[]): Lines {
  const json = values.some(value => value === "" || /[\r\n]/.test(value));
  return { json, text: json ? JSON.stringify(values, null, 2) : values.join("\n") };
}

export function readLines({ text, json }: Lines): string[] | null {
  if (!json) return text === "" ? [] : text.split("\n");
  try {
    const values: unknown = JSON.parse(text);
    return Array.isArray(values) && values.every(value => typeof value === "string") ? values : null;
  } catch {
    return null;
  }
}

function validateDraft(draft: Draft, agents: CustomAgentDefinition[], t: Translation): {
  agent?: CustomAgentDefinition; issue?: string;
} {
  const id = draft.editing ? draft.id : draft.id.trim();
  if (!draft.editing && agents.some(agent => agent.id === id)) return { issue: t.customAgentDuplicateId };
  const args = readLines(draft.args);
  const lines = readLines(draft.env);
  if (!args || !lines) return { issue: t.customAgentInvalidArray };
  const env = new Map<string, string>();
  for (const line of lines) {
    if (!line && !draft.env.json) continue;
    const separator = line.indexOf("=");
    const key = line.slice(0, separator);
    if (separator < 1 || !key.trim()) return { issue: t.customAgentInvalidEnv };
    if (env.has(key)) return { issue: t.customAgentDuplicateEnv };
    env.set(key, line.slice(separator + 1));
  }
  const name = draft.name.trim();
  if (!id || !name || !draft.program.trim()) return {};
  return { agent: { id, name, program: draft.program, args, env: Object.fromEntries(env) } };
}

function sameAgent(a: CustomAgentDefinition | undefined, b: CustomAgentDefinition | undefined) {
  if (!a || !b) return a === b;
  return a.name === b.name && a.program === b.program
    && a.args.length === b.args.length && a.args.every((arg, index) => arg === b.args[index])
    && Object.keys(a.env).length === Object.keys(b.env).length
    && Object.entries(a.env).every(([key, value]) => b.env[key] === value);
}

export function CustomAgentsDialog({ projectId, configuration, connected = [], t, onClose }: {
  connected?: string[];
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
  const { agent, issue } = draft ? validateDraft(draft, customAgents, t) : {};
  const [pending, setPending] = useState<CustomAgentDefinition[] | null>(null);
  async function save(next: CustomAgentDefinition[], confirmed = false) {
    if (busy) return;
    if (!confirmed && customAgents.some(previous => {
      if (!connected.includes(previous.id)) return false;
      const current = next.find(item => item.id === previous.id);
      return !current || !sameAgent({ ...previous, name: current.name }, current);
    })) {
      setPending(next);
      return;
    }
    setPending(null);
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
              <ActionButton purpose="manage" disabled={busy || pending !== null || draft !== null} onClick={() => setDraft({
                ...custom, editing: true, args: editableLines(custom.args),
                env: editableLines(Object.entries(custom.env).map(([name, value]) => `${name}=${value}`)),
              })}>{t.edit}</ActionButton>
              <ActionButton purpose="destructive" disabled={busy || pending !== null || draft !== null} onClick={() => void save(customAgents.filter((candidate) => candidate.id !== custom.id))}>{t.customAgentRemove}</ActionButton>
            </li>)}
          </ul>}
        {pending ? <div className="custom-agents-dialog__editor">
          <p>{t.agentSelectionConfirmDescription}</p>
          <EditDecisionGroup confirmLabel={t.agentSelectionConfirm} cancelLabel={t.cancel} busy={busy} confirmDisabled={false}
            onConfirm={() => void save(pending, true)} onCancel={() => setPending(null)} />
        </div> : draft === null
          ? <ActionButton purpose="manage" disabled={busy} onClick={() => setDraft({ editing: false, id: "", name: "", program: "", args: editableLines([]), env: editableLines([]) })}>{t.customAgentAdd}</ActionButton>
          : <div className="custom-agents-dialog__editor">
            <label><span>{t.customAgentId}</span><input readOnly={draft.editing} value={draft.id} onChange={(event) => setDraft({ ...draft, id: event.target.value })} /></label>
            <label><span>{t.customAgentName}</span><input value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} /></label>
            <label><span>{t.customAgentProgram}</span><input value={draft.program} onChange={(event) => setDraft({ ...draft, program: event.target.value })} /></label>
            <label><span>{draft.args.json ? t.customAgentArgsJson : t.customAgentArgs}</span>
              <textarea rows={3} value={draft.args.text} onChange={(event) => setDraft({ ...draft, args: { ...draft.args, text: event.target.value } })} /></label>
            <label><span>{draft.env.json ? t.customAgentEnvJson : t.customAgentEnv}</span>
              <textarea rows={3} value={draft.env.text} onChange={(event) => setDraft({ ...draft, env: { ...draft.env, text: event.target.value } })} /></label>
            {issue && <p role="alert" className="custom-agents-dialog__hint">{issue}</p>}
            <EditDecisionGroup confirmLabel={t.save} cancelLabel={t.cancel} busy={busy} confirmDisabled={conflict || !agent}
              onConfirm={() => {
                if (!agent || conflict) return;
                void save(draft.editing
                  ? customAgents.map(item => item.id === agent.id ? agent : item)
                  : [...customAgents, agent]);
              }}
              onCancel={() => { setDraft(null); setConflict(false); setFailure(null); }} />
          </div>}
      </DialogBody>
    </section>
  </Dialog>;
}
