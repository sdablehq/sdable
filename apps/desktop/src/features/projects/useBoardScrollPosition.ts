import { useCallback, type RefObject } from "react";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";

export type BoardOrigin = { projectId: string; identity: string; changeId: string; blocker: boolean };

export function useBoardScrollPosition(projectId: string, identity: string, origin: RefObject<BoardOrigin | null>) {
  const workspace = useWorkspaceOwner();
  const rememberCard = (changeId: string, blocker = false) => {
    origin.current = { projectId, identity, changeId, blocker };
  };
  const canvasRef = useCallback((canvas: HTMLDivElement | null) => {
    if (!canvas) return;
    const previous = origin.current;
    origin.current = null;
    let pending = previous?.projectId === projectId && previous.identity === identity ? previous : null;
    const saved = workspace.read(projectId).boardScroll;
    const target = saved?.identity === identity ? saved : { left: 0, top: 0 };
    let position = { identity, left: target.left, top: target.top };
    let restoring = true;
    let frame = 0;
    const save = () => {
      if (!restoring) {
        position = { identity, left: canvas.scrollLeft, top: canvas.scrollTop };
        workspace.rememberBoardScroll(projectId, position);
      }
    };
    const stopObserving = () => { resize.disconnect(); content.disconnect(); cancelAnimationFrame(frame); };
    const restore = () => {
      canvas.scrollLeft = target.left;
      canvas.scrollTop = target.top;
      if (pending) {
        const card = canvas.querySelector(`[data-session-drop-change-id="${CSS.escape(pending.changeId)}"]`);
        const button = (pending.blocker && card?.querySelector<HTMLElement>(".board-card__blocker-entry"))
          || card?.querySelector<HTMLElement>(".board-card");
        if (button && document.activeElement === document.body) button.focus({ preventScroll: true });
        if (button || document.activeElement !== document.body) pending = null;
      }
      if (!pending && Math.abs(canvas.scrollLeft - target.left) < 1 && Math.abs(canvas.scrollTop - target.top) < 1) {
        restoring = false;
        stopObserving();
      }
    };
    const schedule = () => { cancelAnimationFrame(frame); frame = requestAnimationFrame(restore); };
    const resize = new ResizeObserver(schedule);
    const observeContent = () => {
      resize.disconnect();
      resize.observe(canvas);
      for (const child of canvas.children) resize.observe(child);
      schedule();
    };
    const content = new MutationObserver(observeContent);
    const takeControl = () => { restoring = false; save(); stopObserving(); };
    canvas.addEventListener("scroll", save);
    canvas.addEventListener("wheel", takeControl, { passive: true });
    canvas.addEventListener("pointerdown", takeControl);
    canvas.addEventListener("keydown", takeControl);
    content.observe(canvas, { childList: true, subtree: Boolean(pending) });
    observeContent();
    restore();
    return () => {
      if (!restoring) workspace.rememberBoardScroll(projectId, position);
      stopObserving();
      canvas.removeEventListener("scroll", save);
      canvas.removeEventListener("wheel", takeControl);
      canvas.removeEventListener("pointerdown", takeControl);
      canvas.removeEventListener("keydown", takeControl);
    };
  }, [workspace, projectId, identity, origin]);
  return { canvasRef, rememberCard };
}
