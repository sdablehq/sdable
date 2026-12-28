import { desktopCapabilities } from "../../lib/desktopCapabilities";
import { applicationStore, type NativePermissions as Permissions } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import { useEffect } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import { invoke } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import { reportError } from "../../lib/errorReporting";
import "./NativePreviewPermissions.scss";

type Permission = "accessibility" | "screenRecording";


let labels = { invalid: "", unknown: "" };
let consumers = 0;
let permissionRequest: Promise<void> | null = null;
function publish(patch: Partial<ReturnType<typeof applicationStore.getState>["nativePermissions"]>) {
  applicationStore.setState(current => ({ nativePermissions: { ...current.nativePermissions, ...patch } }));
}
let readSequence = 0;
let pendingRead: Promise<void> | null = null;
let reconcileRead = false;
let markReadHistorical = false;
function releaseReadIfUnused() {
  if (!consumers && !pendingRead && markReadHistorical) {
    markReadHistorical = false;
    publish({ reading: false, historical: true });
  }
}
export function readNativePermissions(fresh = true): Promise<void> {
  if (!fresh && pendingRead) return pendingRead;
  const sequence = ++readSequence;
  publish({ reading: true, error: null });
  const request = Promise.resolve().then(async () => {
    try {
      const value = await invoke<Permissions>("get_native_preview_permissions");
      if (!value || typeof value.accessibility !== "boolean" || typeof value.screenRecording !== "boolean") {
        const failure = new Error(labels.invalid);
        reportError(failure);
        throw failure;
      }
      if (sequence === readSequence) publish({ value, historical: false, error: null });
    } catch (reason) {
      if (sequence === readSequence) publish({ historical: true, error: toAppResponseError(reason, labels.unknown) });
    } finally {
      if (sequence === readSequence) publish({ reading: false });
      if (pendingRead === request) {
        pendingRead = null;
        const reconcile = reconcileRead && consumers > 0;
        reconcileRead = false;
        if (reconcile) void readNativePermissions(false);
        releaseReadIfUnused();
      }
    }
  });
  pendingRead = request;
  return request;
}
const readPermissions = readNativePermissions;
function requestPermission(permission: Permission) {
  if (permissionRequest) return permissionRequest;
  publish({ requesting: true, error: null });
  permissionRequest = Promise.resolve().then(async () => {
    try {
      await invoke("request_native_preview_permission", { permission });
      if (consumers) await readPermissions();
    } catch {  }
    finally { permissionRequest = null; publish({ requesting: false }); }
  });
  return permissionRequest;
}
function onFocus() {
  if (!consumers || document.visibilityState !== "visible") return;
  if (pendingRead) reconcileRead = true;
  else void readNativePermissions(false);
}
type Props = { active: boolean; revision: number; t: Translation };

export function NativePreviewPermissions(props: Props) {
  const mode = desktopCapabilities().nativePermissionMode;
  if (mode === "systemSettings") return <SystemPermissions {...props} />;
  if (mode !== "connection") return null;
  const { t } = props;
  return <SettingsGroup title={t.nativePreviewTitle}>
    <SettingsRow label={t.nativePreviewConnection} description={t.nativePreviewConnectionDetail} />
  </SettingsGroup>;
}

function SystemPermissions({ active, revision, t }: Props) {
  labels = { invalid: t.nativePreviewInvalidStatus, unknown: t.unknownError };
  const { value: permissions, error, historical, reading, requesting } = useApplicationStore(data => data.nativePermissions);
  useEffect(() => {
    if (!active) return;
    consumers += 1;
    markReadHistorical = false;
    if (consumers === 1) window.addEventListener("focus", onFocus);
    void readNativePermissions(false);
    return () => {
      consumers -= 1;
      if (!consumers) { markReadHistorical = true; releaseReadIfUnused(); window.removeEventListener("focus", onFocus); }
    };
  }, [active, revision, t]);
  const request = requestPermission;
  const read = readPermissions;
  return <SettingsGroup title={t.nativePreviewTitle} className="native-preview-permissions">
    {permissions && <EnvironmentCheckList checks={permissions.checks} historical={historical} t={t} />}
    {(["accessibility", "screenRecording"] as const).map(permission => <SettingsRow key={permission} label={permission === "accessibility" ? t.nativePreviewAccessibility : t.nativePreviewScreenRecording}>
      {reading ? <span className="native-preview-permissions__status">{t.nativePreviewLoading}</span>
        : permissions?.[permission] ? null
        : <ActionButton purpose="assist" disabled={requesting} onClick={() => void request(permission)}>{t.nativePreviewRequest}</ActionButton>}
    </SettingsRow>)}
    {error && <div className="native-preview-permissions__error"><ErrorProjection error={error} fallback={t.unknownError}/><ActionButton purpose="assist" disabled={reading || requesting} onClick={() => void read()}>{t.nativePreviewRetry}</ActionButton></div>}
  </SettingsGroup>;
}
