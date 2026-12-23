import { DisclosureChevron, DisclosureSummary } from "../../components/ui/Disclosure";
import { useEffect, useId, useState } from "react";
import { IconButton } from "../../components/ui/IconButton";
import { RefreshIcon } from "../../components/ui/icons";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import * as storage from "../../lib/storage";
import type { StorageFinding, RuntimeStorageInspection } from "../../types/storage";
import type { Locale, Translation } from "../../i18n/locales";
import { StorageInspectionRow } from "./StorageInspectionRow";
import "./StorageMaintenance.scss";

export function StorageMaintenance({ t, locale, onClose }: { t: Translation; locale: Locale; onClose: () => void }) {
  const titleId = useId();
  const [findings, setFindings] = useState<StorageFinding[] | null>(null);
  const [refresh, setRefresh] = useState(0);
  const [inspectionError, setInspectionError] = useState<ApplicationCommandError | null>(null);
  useEffect(() => {
    let active = true;
    void storage.inspectStorageStatus().then(result => {
      if (active) setFindings(result);
    }).catch(reason => {
      if (active) setInspectionError(toAppResponseError(reason, t.unknownError));
    });
    return () => { active = false; };
  }, [refresh, t.unknownError]);
  const runtimeId = useId();
  const [runtimeOpen, setRuntimeOpen] = useState(false);
  const [runtime, setRuntime] = useState<RuntimeStorageInspection | null>(null);
  const [runtimeError, setRuntimeError] = useState<ApplicationCommandError | null>(null);
  const [busy, setBusy] = useState(false);

  async function refreshRuntime() {
    setRuntimeOpen(true);
    setBusy(true);
    setRuntimeError(null);
    setRuntime(null);
    try {
      setRuntime(await storage.inspectRuntimeStorage());
    } catch (reason) {
      setRuntimeError(toAppResponseError(reason, t.unknownError));
    } finally {
      setBusy(false);
    }
  }

  return <Dialog className="storage-maintenance" labelledBy={titleId} dismissOnBackdrop={false}
    onClose={() => { if (!busy) onClose(); }}>
    <section className="storage-maintenance__surface">
      <header><h2 id={titleId}>{t.storageMaintenance}</h2><IconButton purpose="assist" label={t.storageRefresh} disabled={!findings && !inspectionError} onClick={() => {
        setInspectionError(null); setFindings(null); setRefresh(value => value + 1);
      }}><RefreshIcon aria-hidden="true" /></IconButton><DialogCloseButton label={t.close} onClick={onClose} disabled={busy} /></header>
      <DialogBody>
        {inspectionError && <ErrorProjection error={inspectionError} fallback={t.unknownError} title={t.errorTitle} />}
        {!findings && !inspectionError && <p role="status">{t.storagePreparationPhase("Inspect")}</p>}
        {findings?.map(finding => <StorageInspectionRow key={JSON.stringify([finding.scope, finding.projectId])} finding={finding} t={t} locale={locale} />)}
        <section className="storage-maintenance__runtime" aria-labelledby={`${runtimeId}-title`}>
          <header className="refresh-region-heading">
            <h3 id={`${runtimeId}-title`}>
              <button type="button" className="disclosure-summary" aria-expanded={runtimeOpen}
                aria-controls={runtimeId} onClick={() => setRuntimeOpen(open => !open)}>
                {t.storageRuntime}<DisclosureChevron />
              </button>
            </h3>
            <IconButton purpose="assist" label={`${t.storageRefresh} · ${t.storageRuntime}`} busy={busy} onClick={refreshRuntime}>
              <RefreshIcon aria-hidden="true" />
            </IconButton>
          </header>
          <div id={runtimeId} hidden={!runtimeOpen}>
            {busy && <p role="status">{t.storagePreparationPhase("Inspect")}</p>}
            {runtimeError && <ErrorProjection error={runtimeError} locale={locale} fallback={t.unknownError} title={t.errorTitle} width="100%" />}
            {runtime && <article><p>{runtime.status === "ready" ? t.storageCurrent : runtime.status === "blocked" ? t.storageBlocked : t.storageOld}</p>
              <details><DisclosureSummary>{t.storageTechnicalDetails}</DisclosureSummary>
                {runtime.blockers.map((blocker) => <p key={blocker.relativePath}>{blocker.relativePath} · {blocker.reason}</p>)}
                {runtime.entries.map((entry) => <p key={entry.relativePath}>{entry.relativePath} · {entry.source}</p>)}
              </details>
            </article>}
          </div>
        </section>
      </DialogBody>
    </section>
  </Dialog>;
}
