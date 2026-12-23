import { useEffect, useRef } from "react";
import { createPortal } from "react-dom";
import { DialogCloseButton } from "../../components/ui/Dialog";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { EvidenceContent } from "../evidence/EvidenceContent";
import { useEvidenceOriginal } from "../evidence/useEvidenceOriginal";
import type { Translation } from "../../i18n/locales";
import type { EvidenceRecord } from "../../types/evidence";
import "./EvidenceOriginalDialog.scss";

export function EvidenceOriginal({ record, t }: { record: EvidenceRecord; t: Translation }) {
  const original = useEvidenceOriginal(record, t.unknownError);
  const zh = t.close === "关闭";
  if (original.state === "error") return <div>
    <ErrorProjection error={original.error} compact />
    <ActionButton purpose="assist" onClick={original.retry}>{t.retry}</ActionButton>
  </div>;
  if (original.state === "loading") return <p role="status">{t.loading}</p>;
  return <EvidenceContent key={original.identity} kind={record.kind} content={original.content ?? ""}
    summary={record.summary} origin={record.origin} locale={zh ? "zh-CN" : "en-US"} />;
}

export function EvidenceOriginalDialog({ record, t, onClose }: {
  record: EvidenceRecord; t: Translation; onClose: () => void;
}) {
  const zh = t.close === "关闭";
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    const trigger = document.activeElement;
    const element = dialog.current;
    element?.showModal();
    return () => {
      element?.close();
      if (trigger instanceof HTMLElement && trigger.isConnected && trigger.getClientRects().length) trigger.focus({ preventScroll: true });
    };
  }, []);
  return createPortal(<dialog ref={dialog} className="evidence-dialog evidence-dialog__card" aria-label={record.summary ?? (zh ? "证明原件" : "Evidence original")} onCancel={event => { event.preventDefault(); onClose(); }}>
      <header className="evidence-dialog__heading"><h3>{zh ? "原始材料" : "Original material"}</h3><DialogCloseButton label={t.close} onClick={onClose} /></header>
      <div className="evidence-dialog__body" tabIndex={0}>
        <EvidenceOriginal record={record} t={t} />
      </div>
  </dialog>, document.body);
}
