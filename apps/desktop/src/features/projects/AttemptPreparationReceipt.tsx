import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { getAttemptPreparation } from "../../lib/desktop";
import type { WorkspacePreparationRun } from "../../types/workspacePreparation";

type Props = { projectId: string; attemptId: string; revision: number; t: Translation };

export function AttemptPreparationReceipt({ projectId, attemptId, revision, t }: Props) {
  const [receipt, setReceipt] = useState<WorkspacePreparationRun | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let active = true;
    setError(null);
    void getAttemptPreparation(projectId, attemptId).then(
      result => { if (active) setReceipt(result); },
      reason => { if (active) setError(reason); },
    );
    return () => { active = false; };
  }, [projectId, attemptId, revision, retry]);

  if (error != null) return <div>
    <ErrorProjection compact error={error} fallback={t.unknownError} />
    <ActionButton purpose="assist" onClick={() => setRetry(value => value + 1)}>{t.retry}</ActionButton>
  </div>;
  if (receipt?.status !== "failed") return null;
  return <section className="change-runtime-group" aria-label={t.workspacePreparationFailed}>
    <h4>{t.workspacePreparationFailed}</h4>
    <code>{receipt.workspace}</code>
    <pre>{receipt.command}</pre>
    {receipt.output && <pre>{receipt.output}</pre>}
    {receipt.outputTruncated && <small>{t.workspacePreparationTruncated}</small>}
    <ErrorProjection compact error={receipt.diagnostic ?? receipt.error} fallback={t.unknownError} />
  </section>;
}
