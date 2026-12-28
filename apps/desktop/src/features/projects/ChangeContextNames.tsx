import { ObjectReference } from "../exploration/WorkObject";
import { useWork } from "../exploration/work";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import { useEffect, useState } from "react";
import { getChangeSummary } from "../../lib/desktop";
import { subscribeProjectionSignals } from "../../actions/subscriptions";
import type { Translation } from "../../i18n/locales";

export function ChangeContextNames({ projectId, ids, t }: { projectId: string; ids: string[]; t: Translation }) {
  const work = useWork();
  const key = JSON.stringify([projectId, ids]);
  const [value, setValue] = useState<{ key: string; names: Record<string, string> } | null>(null);
  const [error, setError] = useState<ApplicationCommandError | null>(null);
  const [retry, setRetry] = useState(0);
  const [revision, setRevision] = useState(0);
  useEffect(() => ids.length ? subscribeProjectionSignals(signal => {
    if (signal.reason === "initial" || signal.projectId && signal.projectId !== projectId ||
      signal.domain && signal.domain !== "change" || signal.coordinatorOnly ||
      signal.resourceId && !ids.includes(signal.resourceId)) return;
    setRevision(signal.sequence);
  }) : undefined, [key]);
  useEffect(() => {
    let active = true; setError(null);
    Promise.all(ids.map(async (id) => [id, (await getChangeSummary(projectId, id)).title] as const)).then((entries) => {
      if (active) setValue({ key, names: Object.fromEntries(entries) });
    }).catch((reason: unknown) => { if (active) setError(toAppResponseError(reason, t.unknownError)); });
    return () => { active = false; };
  }, [key, retry, revision]);
  if (!ids.length) return <small>{t.contextChangesEmpty}</small>;
  return <>{error && <div role="alert"><ErrorProjection compact error={error} fallback={t.unknownError} /><ActionButton purpose="assist" type="button" onClick={() => setRetry((n) => n + 1)}>{t.changePageRetry}</ActionButton></div>}<ul>{ids.map((id) => <li key={id}><ObjectReference item={{kind:"change",id,title:(value?.key === key && value.names[id]) || id,
    unavailable:work?.project !== projectId || !work.catalog.changes.some(c=>c.id===id)}} /></li>)}</ul></>;
}
