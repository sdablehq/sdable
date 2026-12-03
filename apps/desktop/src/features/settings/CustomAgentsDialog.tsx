import { useState } from "react";
import type { AgentConfiguration, CustomAgentDefinition } from "../../types/session";
import type { Translation } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { setCustomAgents } from "../../lib/desktop";
import { reportError } from "../../lib/errorReporting";
import "./CustomAgentsDialog.scss";

type Draft = { id: string; name: string; program: string; args: string; env: string };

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

export function CustomAgentsDialog({ configuration, t, onClose }: {
  configuration: AgentConfiguration | null;
  t: Translation;
  onClose: () => void;
}) {
  const [basis, setBasis] = useState(configuration);
  const customAgents = basis?.customAgents ?? [];
  const [draft, setDraft] = useState<Draft | null>(null);
  const [busy, setBusy] = useState(false);
  async function save(next: CustomAgentDefinition[]) {
    if (busy) return;
    setBusy(true);

    try {
      if (!basis?.revision) { reportError(new Error(t.unknownError)); return; }
      setBasis(await setCustomAgents(next, basis.revision));
      setDraft(null);
    } catch {  } finally {
      setBusy(false);
    }
  }
  return <Dialog className="custom-agents-dialog">
    <section role="dialog" aria-modal="true" aria-label={t.customAgents} className="custom-agents-dialog__surface">
      <header>
        <h2>{t.customAgents}</h2>
        <DialogCloseButton label={t.close} onClick={onClose} />
      </header>
      <p className="custom-agents-dialog__hint">{t.customAgentHint}</p>
      {customAgents.length === 0
        ? <p className="custom-agents-dialog__empty">{t.customAgentEmpty}</p>
        : <ul className="custom-agents-dialog__list">
          {customAgents.map((custom) => <li key={custom.id}>
            <div><strong>{custom.name}</strong><code>{custom.args.length > 0 ? `${custom.program} ${custom.args.join(" ")}` : custom.program}</code></div>
            <ActionButton purpose="destructive" disabled={busy} onClick={() => void save(customAgents.filter((candidate) => candidate.id !== custom.id))}>{t.customAgentRemove}</ActionButton>
          </li>)}
        </ul>}
      {draft === null
        ? <ActionButton purpose="manage" disabled={busy} onClick={() => setDraft({ id: "", name: "", program: "", args: "", env: "" })}>{t.customAgentAdd}</ActionButton>
        : <div className="custom-agents-dialog__editor">
          <label><span>{t.customAgentId}</span><input value={draft.id} onChange={(event) => setDraft({ ...draft, id: event.target.value })} /></label>
          <label><span>{t.customAgentName}</span><input value={draft.name} onChange={(event) => setDraft({ ...draft, name: event.target.value })} /></label>
          <label><span>{t.customAgentProgram}</span><input value={draft.program} onChange={(event) => setDraft({ ...draft, program: event.target.value })} /></label>
          <label><span>{t.customAgentArgs}</span><textarea rows={3} value={draft.args} onChange={(event) => setDraft({ ...draft, args: event.target.value })} /></label>
          <label><span>{t.customAgentEnv}</span><textarea rows={3} value={draft.env} onChange={(event) => setDraft({ ...draft, env: event.target.value })} /></label>
          <EditDecisionGroup confirmLabel={t.save} cancelLabel={t.cancel} busy={busy} confirmDisabled={customAgentFromDraft(draft) === null}
            onConfirm={() => { const next = customAgentFromDraft(draft); if (next) void save([...customAgents.filter((candidate) => candidate.id !== next.id), next]); }}
            onCancel={() => setDraft(null)} />
        </div>}
    </section>
  </Dialog>;
}
