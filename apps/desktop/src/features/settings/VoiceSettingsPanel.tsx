import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";
import { controlDictation, getDictationModelStatus, removeDictationModel, startDictation } from "../../lib/dictation";
import { applicationStore, type VoiceModelState } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";

function publish(voiceModel: VoiceModelState) {
  applicationStore.setState({ voiceModel });
}

// A settings download continues while the user switches sections.
async function refresh() {
  const current = applicationStore.getState().voiceModel?.phase;
  if (current === "downloading" || current === "removing" || current === "checking") return;
  publish({ phase: "checking" });
  try { publish({ phase: await getDictationModelStatus() }); }
  catch { publish({ phase: "failed" }); }
}

async function download(updating: boolean) {
  const failed = updating ? "updateFailed" : "downloadFailed";
  const id = crypto.randomUUID();
  publish({ phase: "downloading", id, percent: 0 });
  try {
    const result = await startDictation(id, "download", event => {
      const current = applicationStore.getState().voiceModel;
      if (event.kind === "downloading" && current?.phase === "downloading" && current.id === id) {
        publish({ ...current, percent: event.percent });
      }
    });
    if (result.kind === "cancelled") {
      publish({ phase: await getDictationModelStatus() });
    } else {
      publish({ phase: result.kind === "prepared" ? "installed" : result.kind === "busy" ? "busy" : failed });
    }
  } catch { publish({ phase: failed }); }
}

async function remove() {
  publish({ phase: "removing" });
  try { publish({ phase: await removeDictationModel() }); }
  catch { publish({ phase: "removeFailed" }); }
}

export function VoiceSettingsPanel({ t }: { t: Translation }) {
  return <SettingsGroup title={t.chatVoice}><VoiceModelRow t={t} /></SettingsGroup>;
}

export function VoiceModelRow({ t, revision = 0 }: { t: Translation; revision?: number }) {
  const model = useApplicationStore(data => data.voiceModel);
  const [confirm, setConfirm] = useState(false);
  useEffect(() => { setConfirm(false); void refresh(); }, [revision]);
  const phase = model?.phase ?? "checking";
  const updating = phase === "updateAvailable" || phase === "updateFailed";
  const labels = {
    checking: t.voiceChecking, installed: t.voiceInstalled, missing: t.voiceMissing, invalid: t.voiceInvalid,
    downloading: model?.phase === "downloading" && model.percent > 0 && model.percent < 100
      ? t.voiceProgress(model.percent) : t.voiceDownloading,
    removing: t.voiceRemoving, busy: t.voiceBusy, failed: t.voiceReadFailed,
    updateAvailable: t.voiceUpdateAvailable, cleanupPending: t.tiltCleanupPending,
    downloadFailed: t.voiceDownloadFailed, updateFailed: t.voiceDownloadFailed, removeFailed: t.voiceRemoveFailed,
  };
  return <SettingsRow label={t.voiceModel} description={confirm ? t.voiceRemoveHint : labels[phase]}>
    {model?.phase === "downloading" &&
      <ActionButton type="button" purpose="assist" onClick={() => void controlDictation(model.id, "cancel").catch(() => false)}>{t.cancel}</ActionButton>}
    {!confirm && (phase === "missing" || updating || phase === "downloadFailed") &&
      <ActionButton type="button" purpose="manage" onClick={() => void download(updating)}>{updating ? t.voiceUpdate : t.download}</ActionButton>}
    {(phase === "failed" || phase === "busy") &&
      <ActionButton type="button" purpose="manage" onClick={() => void refresh()}>{t.retry}</ActionButton>}
    {(phase === "installed" || updating || phase === "removeFailed" || phase === "invalid") && !confirm &&
      <ActionButton type="button" purpose="remove" onClick={() => setConfirm(true)}>{t.delete}</ActionButton>}
    {phase === "cleanupPending" && !confirm &&
      <ActionButton type="button" purpose="manage" onClick={() => setConfirm(true)}>{t.tiltCleanupRetry}</ActionButton>}
    {confirm && <>
      <ActionButton type="button" purpose="assist" onClick={() => setConfirm(false)}>{t.cancel}</ActionButton>
      <ActionButton type="button" purpose="destructive" onClick={() => { setConfirm(false); void remove(); }}>{t.voiceConfirm}</ActionButton>
    </>}
  </SettingsRow>;
}
