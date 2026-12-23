import { useEffect, useRef, useState } from "react";
import type { ExplorationProps, EditRoute } from "./ExplorationPage";
import { isWorkingCopy, type Conversation, type Experiment, type PreviewContent } from "./data";
import type { PreviewNote } from "../../state/workspace/workspaceStore";
import { editMessage } from "./experimentEdit";

type Request = {
  origin: string;
  session?: string;
  revision: number;
  phase: "sending" | "sent" | "running" | "finished" | "unknown";
  previous: ExplorationProps["turn"];
};
// Leaving the preview must not re-enable Finish while the same edit is in flight.
export function useEditRequests(turn: ExplorationProps["turn"]) {
  const [requests, setRequests] = useState<Record<string, Request | undefined>>({});
  useEffect(() => {
    if (!turn) return;
    setRequests((all) => {
      let next = all;
      for (const [experimentId, entry] of Object.entries(all)) {
        if (!entry || entry.session !== turn.session || entry.previous === turn) continue;
        if (next === all) next = { ...all };
        next[experimentId] = { ...entry, previous: turn, phase: turn.running ? "running" : "finished" };
      }
      return next;
    });
  }, [turn, requests]);
  const editing = (experiment: Experiment) => {
    const request = requests[experiment.id];
    return (
      !!request &&
      experiment.workspace?.revision === request.revision &&
      (request.phase === "sending" || request.phase === "running" || request.phase === "sent")
    );
  };
  return { requests, setRequests, editing };
}

type Context = Pick<ExplorationProps, "zh" | "sendEdit" | "turn"> & {
  edits: ReturnType<typeof useEditRequests>;
  current: PreviewContent | undefined;
  experiment: Experiment;
  recipient: Conversation | undefined;
  canEdit: boolean;
};

export function useExperimentEdit({ current, experiment, recipient, canEdit, zh, sendEdit, turn, edits }: Context) {
  const { requests, setRequests } = edits;
  const surface = useRef<HTMLDivElement>(null);
  const id = experiment.id;
  const state = current && isWorkingCopy(current) ? requests[id] : undefined;
  const changed = state && current && isWorkingCopy(current) && current.revision !== state.revision;
  const updated = changed && current.source === state.session;
  useEffect(() => {
    if (!changed) return;
    const timer = setTimeout(() => setRequests((all) => (all[id] === state ? { ...all, [id]: undefined } : all)), 3200);
    return () => clearTimeout(timer);
  }, [changed, id, state]);

  const unavailable = zh
    ? "未能发送，请检查会话和 Agent 连接。"
    : "Unable to send. Check the session and agent connection.";
  const send = async (notes: PreviewNote[], kind: EditRoute["kind"]) => {
    if (!current || !isWorkingCopy(current) || !canEdit)
      return zh ? "请重新打开当前工作区再圈选。" : "Reopen the current workspace to mark it.";
    if (!recipient)
      return experiment.originSpace || experiment.space
        ? zh
          ? "请先在这个空间关联一个可用会话。"
          : "Link an active conversation in this space first."
        : zh
          ? "请先选择项目会话。还没有会话时，可从左上角新建并发送消息。"
          : "Choose a project conversation first. To start one, use New session and send a message.";
    if (!sendEdit || !notes.length) return unavailable;
    const request: Request = { origin: recipient.id, revision: current.revision, phase: "sending", previous: turn };
    const commit = (next?: Request) => setRequests((all) => ({ ...all, [id]: next }));
    commit(request);
    try {
      const route: EditRoute =
        kind === "fresh"
          ? {
              kind,
              space: experiment.space,
              request: "annotation-" + notes[0]!.id,
              title: Array.from((zh ? "批注修改 · " : "Edit · ") + experiment.title)
                .slice(0, 120)
                .join(""),
            }
          : { kind };
      const result = await sendEdit(recipient.id, editMessage(experiment, current, notes, zh), route);
      if (result.kind === "unconfirmed") {
        commit();
        return zh ? "发送结果待确认。可用原批注重试。" : "Delivery unconfirmed. Retry with the original annotations.";
      }
      if (result.kind === "admission-failed") {
        commit();
        return result.reason || unavailable;
      }
      commit({ ...request, session: result.sessionId, phase: result.kind === "accepted" ? "sent" : "unknown" });
      return result.kind === "accepted"
        ? undefined
        : zh
          ? "发送结果待确认，请先查看会话。"
          : "Delivery unconfirmed. Check the conversation first.";
    } catch {
      commit();
      return unavailable;
    }
  };
  const label =
    state &&
    (changed
      ? updated
        ? zh
          ? "工作区已更新"
          : "Workspace updated"
        : undefined
      : {
          sending: zh ? "正在发送…" : "Sending…",
          sent: zh ? "已发送 · 查看会话" : "Sent · View chat",
          running: zh ? "正在修改 · 查看会话" : "Editing · View chat",
          finished: zh ? "查看回复" : "View response",
          unknown: zh ? "发送结果待确认 · 查看会话" : "Unconfirmed · Check chat",
        }[state.phase]);
  return {
    surface,
    send,
    session: state?.session,
    origin: state?.origin,
    label,
    busy: !!state && edits.editing(experiment),
  };
}
