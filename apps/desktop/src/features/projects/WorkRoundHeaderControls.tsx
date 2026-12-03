import { OperationStatusDialog } from "../../components/ui/OperationStatusDialog";
import { useRef, useState } from "react";
import { IconButton } from "../../components/ui/IconButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { PauseIcon, PlayIcon, StopFilledIcon } from "../../components/ui/icons";
import type { Locale, Translation } from "../../i18n/locales";
import { useWorkRoundControl } from "./WorkRoundControlContext";
import type { WorkflowControl } from "../../lib/workRound";
import "./workRoundPresentation.scss";

const changeStopCopy = {
  "zh-CN": { group: "Change 组合停止", stop: "停止此 Change 的会话和运行资源", failed: "停止 Change 失败" },
  "en-US": { group: "Change stop controls", stop: "Stop this Change’s sessions and runtime resources", failed: "Failed to stop Change" },
} as const;

type Play = (commandId: string) => Promise<WorkflowControl | null>;

function WorkRoundPlaybackButton({ playing, busy, t, onClick }: {
  playing: boolean; busy: boolean; t: Translation; onClick: () => void;
}) {
  return <IconButton purpose="assist" label={playing ? t.workRoundPause : t.workRoundPlay} busy={busy} onClick={onClick}>
    {playing ? <PauseIcon aria-hidden="true" /> : <PlayIcon aria-hidden="true" />}
  </IconButton>;
}

export function BoardWorkRoundPlayback({ playing, disabled, t, changePlayback }: {
  playing: boolean; disabled: boolean; t: Translation; changePlayback: (playing: boolean, commandId: string) => Promise<unknown>;
}) {
  const active = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  async function change() {
    if (active.current || disabled) return;
    active.current = true;
    setBusy(true);
    setError(null);
    try { await changePlayback(!playing, crypto.randomUUID()); }
    catch (failure) { setError(failure); }
    finally { active.current = false; setBusy(false); }
  }
  return <>
    <WorkRoundPlaybackButton playing={playing} busy={busy || disabled} t={t} onClick={() => void change()} />
    {error != null && <ErrorProjection compact error={error} fallback={t.workRoundStatusFailed} />}
  </>;
}

export function WorkRoundHeaderControls({ locale, t, onPlay }: { locale: Locale; t: Translation; onPlay?: Play }) {
  const { value, error, busy, stopping, stopError, scope, toggle, stopExecution } = useWorkRoundControl();
  const stop = changeStopCopy[locale];
  const scopeKey = scope ? JSON.stringify([scope.projectId, scope.changeId]) : null;
  const [stopProgress, setStopProgress] = useState<{ scopeKey: string; commandId: string } | null>(null);
  function stopChange() {
    const commandId = crypto.randomUUID();
    if (scopeKey) setStopProgress({ scopeKey, commandId });
    void stopExecution(commandId);
  }

  return <div className="work-round-header">
    <div className="work-round-header__actions" role="group" aria-label={t.workRoundControls}>
      {value && <WorkRoundPlaybackButton playing={value.playing} busy={busy} t={t} onClick={() => void toggle(onPlay)} />}
      {error != null && <ErrorProjection compact error={error} fallback={t.workRoundStatusFailed} />}
    </div>
    <div className="work-round-header__actions" role="group" aria-label={stop.group}>
      <IconButton purpose="assist" label={stop.stop} busy={stopping} onClick={stopChange}>
        <StopFilledIcon className="work-round-header__pause-icon" aria-hidden="true" />
      </IconButton>
      {stopProgress && <OperationStatusDialog key={stopProgress.commandId} identity={stopProgress.commandId} active={stopProgress.scopeKey === scopeKey} title={stop.stop}
        busy={stopping} error={stopError} t={t} />}
      {stopError != null && <ErrorProjection compact error={stopError} fallback={stop.failed} />}
    </div>
  </div>;
}
