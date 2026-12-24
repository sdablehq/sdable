import type { PointerEvent } from "react";
import { getChangeSummary } from "../../lib/desktop";
import { toAppResponseError } from "../../lib/errors";
import type { ChangeSummary } from "../../types/change";
import type { SessionSubject } from "../../types/session";
import type { SessionActionScope } from "./useProjectEntrySessionActions";

export function newSessionPointerActions(
  scope: SessionActionScope,
  beginDiscussionRead: (projectId: string) => () => boolean,
  openPendingBehaviorSession: (subject: SessionSubject) => void,
  openPendingSessionForChange: (change: ChangeSummary) => void,
) {
  const {
    selectedProject, t, setNewSessionDragLine, openSpec, principles, setChatStartError,
    behaviorPanel, newSessionPointer, newSessionDragTarget, suppressNewSessionClick,
  } = scope;

  function findNewSessionDropTarget(clientX: number, clientY: number) {
    const element = document.elementFromPoint(clientX, clientY);
    const behavior = element?.closest<HTMLElement>("[data-session-drop-behavior-kind][data-session-drop-behavior-key]");
    if (behavior?.dataset.sessionDropBehaviorKind && behavior.dataset.sessionDropBehaviorKey) {
      return `${behavior.dataset.sessionDropBehaviorKind}:${behavior.dataset.sessionDropBehaviorKey}`;
    }
    return element?.closest<HTMLElement>("[data-session-drop-change-id]")?.dataset.sessionDropChangeId ?? null;
  }

  function startNewSessionPointer(event: PointerEvent<HTMLButtonElement>) {
    if (event.button !== 0) return;
    suppressNewSessionClick.current = false;
    const bounds = event.currentTarget.getBoundingClientRect();
    event.currentTarget.setPointerCapture(event.pointerId);
    newSessionPointer.current = {
      pointerId: event.pointerId,
      startX: event.clientX,
      startY: event.clientY,
      anchorX: bounds.left + 17,
      anchorY: bounds.top + bounds.height / 2,
      dragging: false,
    };
  }

  function moveNewSessionPointer(event: PointerEvent<HTMLButtonElement>) {
    const pointer = newSessionPointer.current;
    if (!pointer || pointer.pointerId !== event.pointerId) return;
    const distance = Math.hypot(event.clientX - pointer.startX, event.clientY - pointer.startY);
    if (!pointer.dragging && distance < 5) return;
    pointer.dragging = true;
    suppressNewSessionClick.current = true;
    const targetChangeId = findNewSessionDropTarget(event.clientX, event.clientY);
    newSessionDragTarget.current = targetChangeId;
    setNewSessionDragLine({ startX: pointer.anchorX, startY: pointer.anchorY, endX: event.clientX, endY: event.clientY, targetChangeId });
  }

  function finishNewSessionPointer(event: PointerEvent<HTMLButtonElement>) {
    const pointer = newSessionPointer.current;
    if (!pointer || pointer.pointerId !== event.pointerId) return;
    if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
    const wasDragging = pointer.dragging;
    const targetChangeId = newSessionDragTarget.current;
    newSessionPointer.current = null;
    newSessionDragTarget.current = null;
    setNewSessionDragLine(null);
    if (!wasDragging) return;
    if (behaviorPanel && targetChangeId) {
      const separator = targetChangeId.indexOf(":");
      const kind = targetChangeId.slice(0, separator);
      const key = targetChangeId.slice(separator + 1);
      if (kind === "principle") {
        const principle = principles?.find((item) => item.key === key);
        if (principle) openPendingBehaviorSession({ kind: "principle", key });
      } else if (kind === "spec") {
        const spec = openSpec?.entries.find((item) => item.key === key);
        if (spec) openPendingBehaviorSession({ kind: "spec", key });
      }
      return;
    }
    const projectId = selectedProject?.id;
    if (!targetChangeId || !projectId) return;
    const isCurrent = beginDiscussionRead(projectId);
    void getChangeSummary(projectId, targetChangeId).then(change => {
      if (isCurrent()) openPendingSessionForChange(change);
    }).catch(reason => {
      if (isCurrent()) setChatStartError(toAppResponseError(reason, t.unknownError));
    });
  }

  function cancelNewSessionPointer() {
    newSessionPointer.current = null;
    newSessionDragTarget.current = null;
    setNewSessionDragLine(null);
  }

  return { startNewSessionPointer, moveNewSessionPointer, finishNewSessionPointer, cancelNewSessionPointer };
}
