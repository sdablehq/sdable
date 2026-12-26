import { Channel } from "@tauri-apps/api/core";
import { invoke } from "./desktopInvoke";

export type VoiceSource = "cached" | "download" | "import";
export type VoiceUpdate = { kind: "ready" | "loading" | "transcribing" | "retry" } | { kind: "recording"; level: number }
  | { kind: "downloading"; percent: number };
type VoiceResult = { kind: "text"; text: string }
  | { kind: "setup" | "prepared" | "microphone" | "busy" | "empty" | "cancelled" };

export function startDictation(id: string, source: VoiceSource, update: (event: VoiceUpdate) => void) {
  return invoke<VoiceResult>("start_dictation", { id, source, events: new Channel<VoiceUpdate>(update) },
    { reportFailure: false });
}

export function controlDictation(id: string, action: "finish" | "retry" | "cancel") {
  return invoke<boolean>("control_dictation", { id, action }, { reportFailure: false });
}

export type ModelStatus = "installed" | "missing" | "invalid" | "busy" | "updateAvailable" | "cleanupPending";
export function getDictationModelStatus() {
  return invoke<ModelStatus>("get_dictation_model_status", {}, { reportFailure: false });
}

export function removeDictationModel() {
  return invoke<ModelStatus>("remove_dictation_model", {}, { reportFailure: false });
}
