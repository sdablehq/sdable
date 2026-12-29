import { useEffect } from "react";
import { useStore } from "zustand";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { useProjectScope } from "../../state/project/useProjectStore";
import { emptyQueueRead, retainSessionQueue } from "../../state/project/sessionQueue";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { Locale } from "../../i18n/locales";

type Props = {
  request: Pick<AgentInteractionRequest, "projectId" | "sessionId" | "continuation">;
  locale: Locale;
};

export function InteractionContinuationStatus({ request, locale }: Props) {
  if (!request.continuation || request.continuation.error != null) return null;
  if (!request.sessionId) return <p role="status">{locale === "zh-CN" ? "回答已保存，无法确定来源会话，未发送" : "Answer saved but not sent because the source session is unknown"}</p>;
  if (!request.continuation.turnId || !request.projectId) return <p role="status">{locale === "zh-CN" ? "处理结果已保存；接续状态尚未确认" : "Response saved; continuation status unconfirmed"}</p>;
  return <SourceQueueStatus request={request} projectId={request.projectId} locale={locale} />;
}

function SourceQueueStatus({ request, projectId, locale }: Props & { projectId: string }) {
  const project = useProjectScope(projectId);
  const sessionId = request.sessionId;
  const queue = useStore(project.store, data => data.sessions.queues[sessionId] ?? emptyQueueRead);
  useEffect(() => retainSessionQueue(project, sessionId), [project, sessionId]);
  const message = queue.value.messages.find(item => item.turnId === request.continuation?.turnId);
  const state = queue.loading || queue.error != null ? undefined : message?.state;
  const zh = locale === "zh-CN";
  const label = state === "pending" ? (zh ? "接续待派发" : "Continuation awaiting dispatch")
    : state === "suspended" ? (zh ? "接续已暂停，等待明确恢复" : "Continuation suspended; explicit recovery required")
    : state === "dispatching" ? (zh ? "接续正在派发，受理结果待确认" : "Continuation dispatching; admission unconfirmed")
    : state === "steering" ? (zh ? "接续正在递送，结果待确认" : "Continuation delivery in progress; result unconfirmed")
    : state === "uncertain" ? (zh ? "接续派发结果未知" : "Continuation dispatch outcome unknown")
    : state === "dispatched" ? (zh ? "接续已派发" : "Continuation dispatched")
    : state === "removed" ? (zh ? "接续队列条目已移除" : "Continuation queue entry removed")
    : (zh ? "接续状态尚未确认" : "Continuation status unconfirmed");
  return <>
    <p role="status">{zh ? "处理结果已保存；" : "Response saved; "}{label}</p>
    <ErrorProjection compact error={queue.error} locale={locale} />
  </>;
}
