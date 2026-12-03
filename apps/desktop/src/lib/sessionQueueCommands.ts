import { invoke } from "./desktopInvoke";
import type { Locale } from "../i18n/locales";
import type { AgentPermissionMode } from "../types/session";
import type { SessionRealtimeSnapshot, SteeringAvailability } from "../types/sessionRealtime";

export type SessionMessageInput = { model: string; reasoningEffort: string | null; serviceTier: string | null; content: string; images: string[]; imageOffsets?: number[]; outputLocale: Locale; permissionMode: AgentPermissionMode };
export type QueuedSessionMessage = { turnId: string; transcriptSequence?: number; revision: number; input: SessionMessageInput; state: "pending" | "suspended" | "dispatching" | "steering" | "uncertain" | "dispatched" | "removed" };
export type SessionMessageQueue = { pauseReason?: "interrupted" | "failed" | "recovered" | "turnEnded" | "uncertain" | null; retryTurnId?: string | null; steering?: SteeringAvailability; paused: boolean; error: string | null; messages: QueuedSessionMessage[] };
export type MessageAdmissionResult = {
  outcome: "queued" | "steered" | "promptRequired" | "uncertain";
  diagnostic?: string;
};
export async function enqueueSessionMessage(sessionId: string, turnId: string, input: SessionMessageInput): Promise<MessageAdmissionResult> {
  return invoke("enqueue_session_message", { sessionId, turnId, input });
}
export async function listSessionMessages(sessionId: string): Promise<SessionMessageQueue> {
  return invoke("list_session_messages", { sessionId });
}
export async function readSessionRealtimeSnapshot(
  projectId: string,
  sessionId?: string,
  changeId?: string,
  sessionIds?: string[],
): Promise<SessionRealtimeSnapshot> {
  return invoke("read_session_realtime_snapshot", {
    projectId,
    ...(sessionId === undefined ? {} : { sessionId }),
    ...(changeId === undefined ? {} : { changeId }),
    ...(sessionIds === undefined ? {} : { sessionIds }),
  });
}
export async function reviseSessionMessage(sessionId: string, turnId: string, revision: number, content: string | null, imageOffsets: number[] = []): Promise<void> {
  return invoke("revise_session_message", { sessionId, turnId, revision, content, imageOffsets });
}
export async function resumeSessionMessages(sessionId: string): Promise<void> {
  return invoke("resume_session_messages", { sessionId });
}
export async function resendSessionMessage(sessionId: string, turnId: string, revision: number): Promise<void> {
  return invoke("resend_session_message", { sessionId, turnId, revision });
}
