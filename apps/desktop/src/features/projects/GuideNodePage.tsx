import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { ApplicationCommandError } from "../../lib/errors";
import type { Translation } from "../../i18n/locales";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import { firstUseGuideNodeReady } from "./firstUseGuideBasis";

type Props = {
  runtime: OpenSpecRuntimeStatus | null;
  historical?: boolean;
  refreshing: boolean;
  busy: boolean;
  error: string | ApplicationCommandError | null;
  t: Translation;
  onRefresh: () => void;
  onSelect: (command: string | null) => void;
  onChoose: () => void;
};

export function GuideNodePage({ runtime, historical = false, refreshing, busy, error, t, onRefresh, onSelect, onChoose }: Props) {
  const [candidatesOpen, setCandidatesOpen] = useState(false);
  const discovered = useRef(false);
  const nodeReady = firstUseGuideNodeReady(runtime);
  const operationBusy = refreshing || busy;
  useEffect(() => {
    if (discovered.current || nodeReady || operationBusy) return;
    discovered.current = true;
    onRefresh();
  }, [nodeReady, operationBusy, onRefresh]);
  return <section className="first-use-guide-node">
    <div className={`first-use-guide-node__current${nodeReady ? " is-ready" : ""}`}>
      <div>
        <strong>{runtime?.node.version ? `v${runtime.node.version.replace(/^v/i, "")}` : t.notAvailable}</strong>
        <code title={runtime?.node.command ?? undefined}>{runtime?.node.command ?? "—"}</code>
      </div>
      {nodeReady && <span className="first-use-guide-node__mark" aria-label={t.runtimeSelected}>✓</span>}
    </div>
    <button type="button" className="first-use-guide__link" aria-expanded={candidatesOpen} onClick={() => setCandidatesOpen((open) => !open)}>
      {t.firstUseGuideNodeChoose}
    </button>
    {candidatesOpen && <div className="first-use-guide-node__candidates">
      {(runtime?.nodeCandidates ?? []).map((candidate) => {
        const active = runtime?.node.command === candidate.command || (runtime?.nodeSelection === "automatic" && candidate.command === runtime.node.command);
        return <button type="button" key={`${candidate.source}:${candidate.command}`} className={active ? "is-active" : ""} aria-pressed={active} disabled={operationBusy}
          onClick={() => candidate.command && onSelect(candidate.command)}>
          <strong>{candidate.version ? `v${candidate.version.replace(/^v/i, "")}` : t.notAvailable}</strong>
          <code title={candidate.command ?? undefined}>{candidate.command ?? "—"}</code>
        </button>;
      })}
      <ActionButton purpose="entry" onClick={onChoose} disabled={operationBusy}>{t.runtimeChoose}</ActionButton>
    </div>}
    {runtime && <EnvironmentCheckList checks={runtime.checks} historical={historical} t={t} compact />}
    <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle} />
    <div className="first-use-guide-node__actions">
      <ActionButton purpose="assist" onClick={onRefresh} disabled={operationBusy}>{t.retry}</ActionButton>
    </div>
  </section>;
}
