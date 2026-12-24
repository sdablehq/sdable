import { useEffect, useRef } from "react";
import type { ExplorationProps, EditRoute } from "./ExplorationPage";
import { isWorkingCopy, type Conversation, type Experiment, type PreviewContent } from "./data";
import type { PreviewNote } from "../../state/workspace/workspaceStore";
import { annotationBlock } from "./experimentEdit";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { EditRequest } from "../../state/workspace/experimentPreview";
import { inFlight, refreshEdit } from "./editProgress";

export function useEditRequests(project: string) {
  const owner = useWorkspaceOwner();
  const requests = useWorkspaceValue(project, (state) => state.preview.requests);
  useEffect(() => {
    for (const [id, entry] of Object.entries(owner.read(project).preview.requests)) {
      if (entry) void refreshEdit(owner, project, id, entry, entry.turnId ? "unknown" : entry.phase);
    }
  }, [owner, project]);
  const editing = (experiment: Experiment) => {
    const request = requests[experiment.id];
    return !!request && experiment.workspace?.revision === request.revision && inFlight(request);
  };
  return { owner, project, requests, editing };
}

type Context = Pick<ExplorationProps, "zh" | "sendEdit"> & {
  edits: ReturnType<typeof useEditRequests>;
  current: PreviewContent | undefined;
  experiment: Experiment;
  recipient: Conversation | undefined;
  canEdit: boolean;
};

export function useExperimentEdit({ current, experiment, recipient, canEdit, zh, sendEdit, edits }: Context) {
  const { owner, project, requests } = edits;
  const surface = useRef<HTMLDivElement>(null);
  const id = experiment.id;
  const state = current && isWorkingCopy(current) ? requests[id] : undefined;
  const changed = state && current && isWorkingCopy(current) && current.revision !== state.revision;
  const updated = changed && current.source === state.session;
  useEffect(() => {
    if (!changed) return;
    const timer = setTimeout(() => owner.updatePreview(project, (p) =>
      p.requests[id] === state ? { ...p, requests: { ...p.requests, [id]: undefined } } : p,
    ), 3200);
    return () => clearTimeout(timer);
  }, [changed, id, state, owner, project]);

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
    const request: EditRequest = { origin: recipient.id, revision: current.revision, phase: "sending" };
    owner.updatePreview(project, (p) => ({ ...p, requests: { ...p.requests, [id]: request } }));
    const commit = (next?: EditRequest) => owner.updatePreview(project, (p) =>
      p.requests[id] === request ? { ...p, requests: { ...p.requests, [id]: next } } : p,
    );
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
      const result = await sendEdit(recipient.id, annotationBlock(experiment, current, notes, "edit"), route);
      if (result.kind === "unconfirmed") {
        commit();
        return zh ? "发送结果待确认。可用原批注重试。" : "Delivery unconfirmed. Retry with the original annotations.";
      }
      if (result.kind === "admission-failed") {
        commit();
        return result.reason || unavailable;
      }
      const accepted: EditRequest = {
        ...request, session: result.sessionId, turnId: result.turnId,
        phase: result.kind === "accepted" ? "sent" : "unknown",
      };
      commit(accepted);
      void refreshEdit(owner, project, id, accepted, accepted.phase);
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
