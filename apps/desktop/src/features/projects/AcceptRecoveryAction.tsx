import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { AcceptanceChecks } from "./AcceptanceChecks";
import { useAcceptInteraction, type AcceptTarget } from "./AcceptInteraction";
import { useAcceptOperationObservation, type AcceptOperationRead } from "./useAcceptOperationObservation";
import type { CardActionFeedback } from "./cardActionFeedback";

export function AcceptRecoveryAction({ projectId, changeId, executionId, commandId, t, observed }: {
  projectId: string; changeId: string; executionId: string | null; commandId?: string; t: Translation; observed?: AcceptOperationRead;
}) {
  const local = useAcceptOperationObservation(observed ? null : { projectId, changeId, executionId, ...(commandId ? { commandId } : {}) });
  const read = observed ?? local;
  if (!read.value && read.loading) return <span role="status">{t.loading}</span>;
  const zh = t.today === "今天";
  const issue = read.error ?? read.value?.receiptDiagnostic;
  const recovery = !issue && !read.loading ? read.value?.recovery : null;
  const active = read.value?.active;
  const sameOwner = active && (read.value?.actionExecution?.sourceCommandId ?? commandId) === active.commandId;
  const done = !issue && read.value?.stage === "Done";
  return <div role="status">
    {done && <p>{zh ? "当前 Change 已完成；原操作结果保持不变。" : "The Change is complete; the original operation result remains unchanged."}</p>}
    {sameOwner && <p>{zh ? "原验收执行仍由 Host 持有。" : "The Host still owns the original acceptance execution."}</p>}
    {recovery && <RecoveryButton key={recovery.recoveryBasis} target={recovery} t={t} />}
    {issue ? <>
      <ErrorProjection compact error={issue} fallback={t.unknownError} />
      <span>{zh ? "当前处理资格读取失败，无法据此恢复原操作。" : "The current eligibility could not be read."}</span>
      <ActionButton purpose="assist" onClick={read.retry}>{t.retry}</ActionButton>
    </> : !done && !active && !recovery && !read.loading && <>
      <span>{zh ? "无法确定原操作的恢复资格。" : "The original operation's recovery eligibility is unknown."}</span>
      <ActionButton purpose="assist" onClick={read.retry}>{t.retry}</ActionButton>
    </>}
  </div>;
}

function RecoveryButton({ target, t }: { target: AcceptTarget; t: Translation }) {
  const owner = useAcceptInteraction();
  const mounted = useRef(false);
  const [busy, setBusy] = useState(false);
  const [feedback, setFeedback] = useState<Parameters<CardActionFeedback>[0] | null>(null);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  async function recover() {
    setBusy(true);
    setFeedback(null);
    try {
      await owner.acceptFromCard(target, () => mounted.current, result => { if (mounted.current) setFeedback(result); });
    } catch (error) {
      if (mounted.current) setFeedback({ kind: "failure", reason: error });
    } finally {
      if (mounted.current) setBusy(false);
    }
  }
  return <>
    <ActionButton purpose="advance" busy={busy} busyLabel={t.acceptCheckingLabel} onClick={() => void recover()}>{t.recoverAccept}</ActionButton>
    {feedback?.kind === "failure" && <ErrorProjection compact error={feedback.reason} fallback={t.unknownError} />}
    {feedback?.kind === "accept" && <AcceptanceChecks checks={feedback.preflight.checks} t={t} />}
  </>;
}
