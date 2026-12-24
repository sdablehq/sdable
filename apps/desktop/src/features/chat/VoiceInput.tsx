import { useLayoutEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { CheckIcon, CloseIcon, MicIcon } from "../../components/ui/icons";
import { locales, type Locale } from "../../i18n/locales";
import { controlDictation, startDictation, type VoiceSource } from "../../lib/dictation";

type Phase = "idle" | "prepared" | "setup" | "loading" | "downloading" | "recording" | "transcribing"
  | "retry" | "microphone" | "empty" | "busy" | "failed";

export function VoiceInput({ locale, onInsertText, onActive }: {
  locale: Locale;
  onInsertText: (text: string) => void;
  onActive: (active: boolean) => void;
}) {
  const copy = locales[locale];
  const [phase, setPhase] = useState<Phase>("idle");
  const [levels, setLevels] = useState<number[]>([]);
  const [percent, setPercent] = useState(0);
  const [seconds, setSeconds] = useState(0);
  const current = useRef<string | null>(null);
  const insert = useRef(onInsertText);
  insert.current = onInsertText;
  const active = phase !== "idle";

  function cancel() {
    const id = current.current;
    current.current = null;
    if (id) void controlDictation(id, "cancel").catch(() => {});
    setPhase("idle");
  }

  useLayoutEffect(() => {
    if (!active) return;
    onActive(true);
    const escape = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing) return;
      event.preventDefault();
      event.stopPropagation();
      cancel();
    };
    window.addEventListener("keydown", escape, true);
    window.addEventListener("pagehide", cancel);
    return () => {
      window.removeEventListener("keydown", escape, true);
      window.removeEventListener("pagehide", cancel);
      onActive(false);
    };
  }, [active, onActive]);

  useLayoutEffect(() => () => {
    const id = current.current;
    current.current = null;
    if (id) void controlDictation(id, "cancel").catch(() => {});
  }, []);

  async function begin(source: VoiceSource) {
    if (current.current) return;
    const id = crypto.randomUUID();
    current.current = id;
    setPhase(source === "download" ? "downloading" : "loading");
    setLevels([]);
    setSeconds(0);
    setPercent(0);
    let started = 0;
    try {
      const result = await startDictation(id, source, event => {
        if (current.current !== id) {
          if (event.kind === "ready") void controlDictation(id, "cancel").catch(() => {});
          return;
        }
        if (event.kind === "ready") return;
        if (event.kind === "downloading") setPercent(event.percent);
        if (event.kind === "recording") {
          started ||= performance.now();
          setSeconds(Math.floor((performance.now() - started) / 1000));
          setLevels(previous => [...previous.slice(-39), Math.min(1, Math.sqrt(event.level * 5))]);
        }
        setPhase(event.kind);
      });
      if (current.current !== id) return;
      current.current = null;
      if (result.kind === "text") {
        setPhase("idle");
        insert.current(result.text);
      } else if (result.kind === "cancelled") {
        setPhase("idle");
      } else {
        setPhase(result.kind);
      }
    } catch {
      if (current.current !== id) return;
      current.current = null;
      setPhase("failed");
    }
  }

  async function complete(action: "finish" | "retry") {
    const id = current.current;
    if (!id) return;
    setPhase("transcribing");
    const sent = await controlDictation(id, action).catch(() => false);
    if (!sent && current.current === id) {
      cancel();
      setPhase("failed");
    }
  }

  if (!active) return <button className="assistant-composer__icon-button" type="button"
    title={copy.chatVoice} aria-label={copy.chatVoice} onClick={() => void begin("cached")}>
    <MicIcon size={16} aria-hidden="true" />
  </button>;

  const labels = {
    prepared: copy.voicePrepared, setup: copy.voiceSetup, loading: copy.voiceLoading, downloading: percent && percent < 100 ? copy.voiceProgress(percent) : copy.voiceDownloading,
    recording: copy.voiceRecording, transcribing: copy.voiceTranscribing, retry: copy.voiceRetryText,
    microphone: copy.voiceMicrophone, empty: copy.voiceEmpty, busy: copy.voiceBusy, failed: copy.voiceFailed,
  };
  const setup = phase === "setup" || phase === "failed";
  return <div className="composer-voice">
    <button className="assistant-composer__icon-button" type="button" aria-label={copy.voiceCancel}
      title={copy.voiceCancel} onClick={cancel}><CloseIcon aria-hidden="true" /></button>
    <span role="status">{labels[phase]}</span>
    {phase === "recording" && <>
      <div className="composer-voice__meter" aria-hidden="true">
        {levels.map((level, index) => <i key={index} style={{ height: 2 + level * 20 }} />)}
      </div>
      <time>{String(Math.floor(seconds / 60)).padStart(2, "0")}:{String(seconds % 60).padStart(2, "0")}</time>
      <button type="button" className="assistant-composer__icon-button" aria-label={copy.voiceFinish}
        title={copy.voiceFinish} onClick={() => void complete("finish")}><CheckIcon aria-hidden="true" /></button>
    </>}
    {setup && <>
      <ActionButton type="button" purpose="assist" onClick={() => void begin("import")}>{copy.voiceImport}</ActionButton>
      <ActionButton type="button" purpose="manage" onClick={() => void begin("download")}>{copy.voiceDownload}</ActionButton>
    </>}
    {phase === "prepared" && <ActionButton type="button" purpose="manage" onClick={() => void begin("cached")}>{copy.voiceStart}</ActionButton>}
    {phase === "retry" && <ActionButton type="button" purpose="assist" onClick={() => void complete("retry")}>{copy.voiceRetry}</ActionButton>}
    {["microphone", "empty", "busy", "failed"].includes(phase) &&
      <ActionButton type="button" purpose="assist" onClick={() => void begin("cached")}>{copy.voiceRestart}</ActionButton>}
  </div>;
}
