import { OperationStatusDialog } from "../../components/ui/OperationStatusDialog";
import { applicationStore, type BundleOperation } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { createProjectionRead } from "../../state/projectionRead";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import { NativePreviewPermissions } from "./NativePreviewPermissions";
import { Menu } from "@base-ui/react/menu";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { PreviewBundleIcon } from "./PreviewBundleIcon";
import "./PreviewBundlesPanel.scss";
import { IconButton } from "../../components/ui/IconButton";
import { AddIcon, RefreshIcon } from "../../components/ui/icons";
import { useEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { invoke, checkPreviewBundles, installPreviewBundle, listPreviewBundles, retryPreviewBundleCleanup, uninstallPreviewBundle, upgradePreviewBundle } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import type { PreviewBundleStatus } from "../../types/runtime";
import { useProjectionSignal } from "../../actions/projections";
import { TiltComponentPanel } from "./TiltComponentPanel";

type Props = { t: Translation; active?: boolean; nodeVersion?: string | null | undefined; onOpenRuntime?: () => void; onBundlesChange?: () => void };
function publishBundles(patch: Partial<ReturnType<typeof applicationStore.getState>["bundles"]>) {
  applicationStore.setState(current => ({ bundles: { ...current.bundles, ...patch } }));
}
let errorLabel = "";
const bundleReader = createProjectionRead(listPreviewBundles,
  items => applicationStore.setState(current => ({ bundles: { ...current.bundles, items, usageKnown: true, loading: false, error: null } })),
  reason => publishBundles({ usageKnown: false, loading: false, error: toAppResponseError(reason, errorLabel) }),
);
let checkSequence = 0;
const operations = new Map<string, Promise<{ error?: unknown }>>();
function publishOperation(id: string, operation: BundleOperation | null) {
  applicationStore.setState(current => {
    const next = { ...current.bundles.operations };
    if (operation) next[id] = operation; else delete next[id];
    return { bundles: { ...current.bundles, operations: next } };
  });
}
export async function readBundles() {
  checkSequence += 1;
  publishBundles({ usageKnown: false });
  await bundleReader.refresh();
}
export async function operateBundle(id: string, operation: BundleOperation["operation"], command: () => Promise<unknown>, notify?: () => void) {
  if (operations.has(id)) return operations.get(id);
  bundleReader.supersede();
  const sequence = ++checkSequence;
  publishOperation(id, { id, operation });
  const task = Promise.resolve().then(async () => {
    try {
      const result = await command();
      if (operation === "check" && sequence === checkSequence) {
        publishBundles({ items: result as PreviewBundleStatus[], usageKnown: true, error: null, loading: false });
      } else await readBundles();
      applicationStore.setState(current => ({ bundles: { ...current.bundles, revision: current.bundles.revision + 1 } }));
      notify?.();
      return {};
    } catch (reason) {
      if (operation === "check" && sequence === checkSequence) publishBundles({ error: toAppResponseError(reason, errorLabel), usageKnown: false });
      if (operation !== "check") await readBundles();
      return { error: reason };
    } finally { operations.delete(id); publishOperation(id, null); }
  });
  operations.set(id, task);
  return task;
}

export function PreviewBundlesPanel({ t, active = true, nodeVersion, onOpenRuntime, onBundlesChange }: Props) {
  const bundleIconLabel = (id: string) => id === "tauri" ? t.previewBundleRuntimeTauri : t.previewBundleRuntimeBrowser;
  const popup = usePopupContainer();
  const [infoOpen, setInfoOpen] = useState(false);
  const closeInfo = () => setInfoOpen(false);
  const [selectedId, setSelectedId] = useState<PreviewBundleStatus["id"] | null>(null);
  const state = useApplicationStore(data => data.bundles);
  const { items: bundles, revision, loading, error: loadError, usageKnown } = state;
  const busy = state.operations[selectedId ?? "all"] ?? state.operations.all ?? null;
  errorLabel = t.unknownError;
  const [pendingUninstallId, setPendingUninstallId] = useState<PreviewBundleStatus["id"] | null>(null);
  const [presented, setPresented] = useState<{ id: string; identity: string; title: string; result?: { error?: unknown } | undefined } | null>(null);
  async function maintain(id: PreviewBundleStatus["id"], operation: Exclude<BundleOperation["operation"], "check">,
    title: string, command: () => Promise<unknown>) {
    const identity = crypto.randomUUID();
    setPresented({ id, identity, title });
    const result = await operateBundle(id, operation, command, onBundlesChange);
    setPresented(current => current?.identity === identity ? { ...current, result } : current);
  }
  const initialSignalHandled = useRef(false);
  const wasActive = useRef(false);
  const projectionSignal = useProjectionSignal();

  async function refresh() { await readBundles(); }
  useEffect(() => {
    if (pendingUninstallId && bundles.some(bundle => bundle.id === pendingUninstallId && !bundle.installed)) setPendingUninstallId(null);
  }, [bundles, pendingUninstallId]);

  useEffect(() => {
    const activated = active && !wasActive.current;
    wasActive.current = active;
    if (!active) return;
    if (activated) { initialSignalHandled.current = true; void refresh(); return; }
    if (projectionSignal.reason === "initial") {
      if (initialSignalHandled.current) return;
      initialSignalHandled.current = true;
    } else if (projectionSignal.reason !== "visibility" && projectionSignal.domain !== "preview") return;
    void refresh();
  }, [active, projectionSignal.sequence, projectionSignal.reason, projectionSignal.domain]);

  async function check() {
    publishBundles({ usageKnown: false });
    await operateBundle("all", "check", checkPreviewBundles, onBundlesChange);
  }
  async function install(id: PreviewBundleStatus["id"]) {
    await maintain(id, "install", t.previewBundleInstall, () => installPreviewBundle(id));
  }

  function upgradeBlockReason(bundle: PreviewBundleStatus) {
    if (!usageKnown) return t.previewBundleUpgradeUsageUnknown;
    if (bundle.inUse) return t.previewBundleUpgradeInUse;
    return null;
  }

  async function upgrade(id: PreviewBundleStatus["id"]) {
    await maintain(id, "upgrade", t.previewBundleUpgrade, () => upgradePreviewBundle(id));
  }
  async function uninstall(id: PreviewBundleStatus["id"]) {
    setPendingUninstallId(null);
    await maintain(id, "uninstall", t.previewBundleUninstall, () => uninstallPreviewBundle(id));
  }
  async function retryCleanup(id: PreviewBundleStatus["id"]) {
    await maintain(id, "cleanup", t.previewBundleRetryCleanup, () => retryPreviewBundleCleanup(id));
  }

  const selected = bundles.find(bundle => bundle.id === selectedId);
  const pendingUninstall = bundles.find((bundle) => bundle.id === pendingUninstallId && bundle.installed) ?? null;
  async function manage(id: string) {
    try { await invoke("reveal_preview_bundle_directory", { bundleId: id }); }
    catch {  }
  }
  return <><TiltComponentPanel t={t} active={active}/><section className="preview-settings-panel__bundles" aria-label={t.previewBundlesTitle}>
    <div hidden={selected !== undefined}>
    <header className="preview-bundles-heading"><div className="preview-bundles-heading__title"><h2 className="settings-section-title">{t.previewBundlesTitle}</h2>{bundles.some(bundle => bundle.sourceKind === "test") && <span className="status-chip">{t.previewBundleLocalTest}</span>}</div><IconButton purpose="assist" label={t.refreshRuntime} disabled={busy !== null} onClick={() => void check()}><RefreshIcon size={14} aria-hidden="true" /></IconButton></header>
    {loading && <p role="status">{t.previewComponentLoading}</p>}
    {!loading && !bundles.length && !loadError && <p>{t.previewComponentEmpty}</p>}
    <ErrorProjection error={loadError} fallback={t.unknownError} title={t.errorTitle} />
    <div className="preview-bundle-list">
      {bundles.map((bundle) => { const busy = state.operations[bundle.id] ?? state.operations.all ?? null; return <article className="preview-bundle-row" key={bundle.id}>
        <div className="preview-bundle-row__summary"><button type="button" className="preview-bundle-row__entry" aria-label={`${bundle.id} ${t.previewComponentDetails}`} onClick={() => setSelectedId(bundle.id)}><PreviewBundleIcon id={bundle.id} label={bundleIconLabel(bundle.id)}/><div className="preview-bundle-row__copy"><strong>{bundle.id}</strong><small>{bundle.installedVersion ? `v${bundle.installedVersion} · ${bundle.updateAvailable ? t.previewBundleUpdateAvailable : t.previewBundleInstalled}` : t.previewBundleNotInstalled}</small>{busy?.id === bundle.id && <small role="status">{busy.operation === "install" ? t.previewBundleInstalling : busy.operation === "upgrade" ? t.previewBundleUpgrading : busy.operation === "cleanup" ? t.previewBundleRetryingCleanup : t.previewBundleUninstalling}</small>}</div><span className="preview-bundle-row__chevron" aria-hidden="true">›</span></button>
          {!bundle.installed && !bundle.cleanupPending ? <IconButton purpose="entry" label={`${t.previewBundleInstall} ${bundle.id}`} busy={busy?.id === bundle.id && busy.operation === "install"} disabled={busy !== null} onClick={() => void install(bundle.id)}><AddIcon size={20}/></IconButton> : bundle.installed ? <Menu.Root modal={false}>
            <Menu.Trigger className="preview-bundle-more" aria-label={`${bundle.id} ${t.previewBundleActions}`} disabled={busy !== null}>•••</Menu.Trigger>
            <Menu.Portal {...popup}><Menu.Positioner className="settings-menu-positioner" align="end" sideOffset={4}><Menu.Popup className="preview-bundle-menu">
              <Menu.Item disabled={!bundle.updateAvailable || busy !== null || !usageKnown || bundle.inUse} onClick={() => void upgrade(bundle.id)}>{t.previewBundleUpgrade}</Menu.Item>
              <Menu.Item disabled={!bundle.installedPath || busy !== null} onClick={() => void manage(bundle.id)}>{t.previewOpenDirectory}</Menu.Item>
              <Menu.Item className="destructive" disabled={busy !== null || !usageKnown || bundle.inUse !== false} title={bundle.inUse ? t.previewBundleInUse : undefined} onClick={() => setPendingUninstallId(bundle.id)}>{t.previewBundleUninstall}</Menu.Item>
            </Menu.Popup></Menu.Positioner></Menu.Portal>
          </Menu.Root> : null}
        </div>
        {bundle.installed && bundle.updateAvailable && upgradeBlockReason(bundle) && <small role="status" className="settings-section-description">{upgradeBlockReason(bundle)}</small>}
        {bundle.cleanupPending && <small role="status" className="settings-section-description">{bundle.installed ? t.previewBundleRetiredCleanupPending : t.previewBundleCleanupPending}</small>}
        {bundle.cleanupPending && <ActionButton purpose="assist" busy={busy?.id === bundle.id && busy.operation === "cleanup"} busyLabel={t.previewBundleRetryingCleanup} disabled={busy !== null} onClick={() => void retryCleanup(bundle.id)}>{t.previewBundleRetryCleanup}</ActionButton>}
        {bundle.inUse && <small className="settings-section-description">{t.previewBundleInUse}</small>}
        <EnvironmentCheckList checks={bundle.checks} historical={loadError !== null} t={t} compact />
      </article>; })}
    </div>
    </div>
    {selected && <div className="preview-bundle-detail">
      <nav aria-label={t.previewComponentDetails}><button type="button" className="preview-bundle-back" onClick={() => setSelectedId(null)}>‹ {t.previewBack}</button></nav>
      <header className="preview-bundle-detail__heading"><PreviewBundleIcon id={selected.id} label={bundleIconLabel(selected.id)}/><div><div className="preview-bundles-heading__title"><h2>{selected.id}</h2>{selected.sourceKind === "test" && <span className="status-chip">{t.previewBundleLocalTest}</span>}</div><p>{selected.installedVersion ? t.previewBundleInstalledVersion(selected.installedVersion) : t.previewBundleNotInstalled}</p></div>
        <div className="preview-bundle-detail__actions">
          {!selected.installed && !selected.cleanupPending ? <ActionButton purpose="entry" busy={busy?.id === selected.id && busy.operation === "install"} busyLabel={t.previewBundleInstalling} disabled={busy !== null} onClick={() => void install(selected.id)}>{t.previewBundleInstall}</ActionButton> : selected.installed ? <>
            <ActionButton purpose="assist" busy={busy?.id === selected.id && busy.operation === "upgrade"} busyLabel={t.previewBundleUpgrading} disabled={busy !== null || !selected.updateAvailable || !usageKnown || selected.inUse} onClick={() => void upgrade(selected.id)}>{t.previewBundleUpgrade}</ActionButton>
            {selected.updateAvailable && upgradeBlockReason(selected) && <small role="status" className="settings-section-description">{upgradeBlockReason(selected)}</small>}
            <ActionButton purpose="destructive" disabled={busy !== null || !usageKnown || selected.inUse !== false} title={selected.inUse ? t.previewBundleInUse : undefined} onClick={() => setPendingUninstallId(selected.id)}>{t.previewBundleUninstall}</ActionButton>
            {selected.inUse && <small>{t.previewBundleInUse}</small>}
          </> : null}
          {selected.cleanupPending && <><small role="status" className="settings-section-description">{selected.installed ? t.previewBundleRetiredCleanupPending : t.previewBundleCleanupPending}</small><ActionButton purpose="assist" busy={busy?.id === selected.id && busy.operation === "cleanup"} busyLabel={t.previewBundleRetryingCleanup} disabled={busy !== null} onClick={() => void retryCleanup(selected.id)}>{t.previewBundleRetryCleanup}</ActionButton></>}
        </div>
      </header>
      {busy?.id === selected.id && <p role="status">{busy.operation === "install" ? t.previewBundleInstalling : busy.operation === "upgrade" ? t.previewBundleUpgrading : busy.operation === "cleanup" ? t.previewBundleRetryingCleanup : t.previewBundleUninstalling}</p>}
      <ErrorProjection error={loadError} fallback={t.unknownError} title={t.errorTitle}/>
      <EnvironmentCheckList checks={selected.checks} historical={loadError !== null} t={t} />
      {selected.installed && <>
        <section className="preview-bundle-dependencies" aria-labelledby="preview-dependencies-title">
          <h2 id="preview-dependencies-title" className="settings-section-title">{t.previewDependencies}</h2><div className="settings-group__content">
          <SettingsRow label="Node.js" description={t.previewSharedNode}><span>{nodeVersion ?? t.notAvailable}</span>{onOpenRuntime && <ActionButton purpose="assist" onClick={onOpenRuntime}>{t.previewOpenRuntime} ›</ActionButton>}</SettingsRow>
        {selected.id === "tauri" && <div className="preview-bundle-detail__native"><NativePreviewPermissions key={selected.installedVersion} active={active} revision={revision} t={t}/></div>}
        </div></section>
        <SettingsGroup title={t.previewAdvanced}><SettingsRow label={t.previewBundleInstalledPath}><ActionButton purpose="assist" disabled={busy !== null || !selected.installedPath} onClick={() => void manage(selected.id)}>{t.previewOpenDirectory}</ActionButton></SettingsRow></SettingsGroup>
      </>}
      <footer className="preview-bundle-detail__footer"><ActionButton purpose="assist" onClick={() => setInfoOpen(true)}>{t.previewComponentInfo}</ActionButton></footer>
      {active && infoOpen && <Dialog labelledBy="preview-component-info-title" onClose={closeInfo}>
        <div className="confirmation-card preview-component-info">
          <DialogCloseButton label={t.close} onClick={closeInfo} />
          <h2 id="preview-component-info-title">{selected.id} · {t.previewComponentInfo}</h2>
          <DialogBody>
            {selected.id === "tauri" ? <>
              <p>{t.previewTauriInfo}</p>
              <p>{t.previewTauriPermissions}</p>
              <p>{t.previewTauriScope}</p>
            </> : <p>{t.previewWebInfo}</p>}
          </DialogBody>
        </div>
      </Dialog>}
    </div>}
  </section>{presented && <OperationStatusDialog key={presented.identity} {...presented} active={active} busy={presented.result === undefined} error={presented.result?.error}
    t={t} />}{pendingUninstall && <Dialog className="preview-bundle-uninstall-dialog"><section className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="preview-bundle-uninstall-title"><h2 id="preview-bundle-uninstall-title" className="settings-section-title">{t.previewBundleUninstallTitle}</h2><p className="settings-section-description">{t.previewBundleUninstallDescription(pendingUninstall.name)}</p>{pendingUninstall.inUse && <p role="status" className="settings-section-description">{t.previewBundleInUse}</p>}<ErrorProjection error={loadError} fallback={t.unknownError} title={t.errorTitle} /><ActionGroup className="confirmation-actions"
    secondary={<ActionButton purpose="assist" onClick={() => setPendingUninstallId(null)} disabled={busy !== null}>{t.cancel}</ActionButton>}
    primary={<ActionButton purpose="destructive" onClick={() => void uninstall(pendingUninstall.id)} busy={busy?.id === pendingUninstall.id && busy.operation === "uninstall"} busyLabel={t.previewBundleUninstalling} disabled={busy !== null || !usageKnown || pendingUninstall.inUse !== false} title={pendingUninstall.inUse ? t.previewBundleInUse : undefined}>{t.previewBundleUninstall}</ActionButton>} /></section></Dialog>}</>;
}
