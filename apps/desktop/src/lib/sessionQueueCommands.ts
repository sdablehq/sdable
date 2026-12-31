import { invoke } from "./desktopInvoke";
import type { MessageAdmissionResult, SessionMessageInput } from "../types/sessionMessage";
import type { SessionRealtimeSnapshot, SteeringAvailability } from "../types/sessionRealtime";

export type { MessageAdmissionResult, SessionMessageInput } from "../types/sessionMessage";
export type QueuedSessionMessage = { turnId: string; promptDelivery?: "notSent" | "admitted" | "accepted" | "rejected" | "unknown"; transcriptSequence?: number; revision: number; input: SessionMessageInput; state: "pending" | "suspended" | "dispatching" | "steering" | "uncertain" | "dispatched" | "removed" };
export type SessionMessageQueue = { pauseReason?: "interrupted" | "failed" | "recovered" | "turnEnded" | "uncertain" | null; retryTurnId?: string | null; steering?: SteeringAvailability; paused: boolean; error: string | null; messages: QueuedSessionMessage[] };
export async function enqueueSessionMessage(sessionId: string, turnId: string, input: SessionMessageInput): Promise<MessageAdmissionResult> {
  const { structured, ...message } = input;
  return invoke("enqueue_session_message", { sessionId, turnId, input: message, ...(structured && { structured }) });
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
