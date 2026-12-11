import { useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { copyText } from "../../lib/clipboard";
import { redactDiagnosticText } from "../../lib/errors";
import { shortCommit } from "../../lib/commitIdentity";
import type { AcceptPreflight } from "../../types/change";
import type { GitObservation } from "../../types/project";
import type { Translation } from "../../i18n/locales";

function GitFacts({ observation, t }: { observation: GitObservation; t: Translation }) {
  const paths = [...new Set([...observation.trackedChanges, ...observation.untracked, ...observation.conflicts])];
  return <dl><dt>{t.acceptObservedBranch}</dt><dd><code>{observation.branch ?? t.acceptUnknown}</code></dd>
    <dt>HEAD</dt><dd><code title={observation.head ?? undefined}>{observation.head ? shortCommit(observation.head) : t.acceptUnknown}</code></dd>
    {paths.length > 0 && <><dt>{t.acceptAffectedPaths}</dt><dd><ul>{paths.map(path => <li key={path}><code>{path}</code></li>)}</ul></dd></>}
  </dl>;
}

export function AcceptanceObservations({ facts, t }: { facts: AcceptPreflight; t: Translation }) {
  const payload = redactDiagnosticText(JSON.stringify(facts, null, 2));
  const [copy, setCopy] = useState<{ payload: string; failed: boolean } | null>(null);
  const [busy, setBusy] = useState(false);
  const result = copy?.payload === payload ? copy : null;
  async function copyObservations() {
    setBusy(true);
    try { await copyText(payload); setCopy({ payload, failed: false }); }
    catch { setCopy({ payload, failed: true }); }
    finally { setBusy(false); }
  }
  return <details className="accept-action__observations"><summary>{t.acceptCheckObservations}</summary>
    <ActionButton purpose="assist" disabled={busy} onClick={() => void copyObservations()}>{t.acceptCopyObservations}</ActionButton>
    {result && <span role="status">{result.failed ? t.acceptCopyObservationsFailed : t.copied}</span>}
    {result?.failed && <textarea aria-label={t.acceptCheckObservations} readOnly value={payload} onFocus={event => event.currentTarget.select()} />}
    {facts.writerHolder && <p>{t.acceptWriterHolder}: <code>{facts.writerHolder}</code></p>}
    {facts.openspecValidation && <section><h3>{t.acceptCheckTitle("openSpecValidation")} · {facts.openspecValidation.name}</h3><ul>{facts.openspecValidation.issues.map((issue, index) => <li key={index}><code>{issue.path || t.acceptUnknown}</code> · {issue.level} · {issue.message}</li>)}</ul></section>}
    {facts.destinationObservation && <section><h3>{t.acceptDestination}</h3><p>{t.acceptExpectedBranch}: <code>{facts.destinationRef ?? t.acceptUnknown}</code></p><GitFacts observation={facts.destinationObservation} t={t} /></section>}
    {facts.worktreeObservation && <section><h3>{t.acceptWorktree}</h3><code>{facts.worktreeObservation.path}</code><GitFacts observation={facts.worktreeObservation.git} t={t} /></section>}
  </details>;
}
