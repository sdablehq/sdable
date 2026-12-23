import { createRef, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useWork } from "../exploration/work";
import { WorkspaceRail } from "./WorkspaceRail";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import type { SessionSpace } from "../../types/session";

type SessionRailProps = {
  space: SessionSpace;
  label: string;
  newSessionControl: ReactNode;
  children: ReactNode;
};

export function useRailScroll(projectId: string, section: SessionSpace | "currentWork", enabled = true) {
  const owner = useWorkspaceOwner();
  const scroll = useMemo(() => createRef<HTMLDivElement>(), [projectId, section]);
  useLayoutEffect(() => {
    const element = scroll.current;
    if (!enabled || !element) return;
    let top = owner.read(projectId).railScroll[section] ?? 0;
    let restoring = true;
    const remember = () => {
      // A hidden drawer has no layout. Its scroll events do not represent user input.
      if (!restoring && element.clientHeight) top = element.scrollTop;
    };
    const finish = () => {
      restoring = false;
      content.disconnect();
      resize.disconnect();
      element.removeEventListener("wheel", takeOver);
      element.removeEventListener("pointerdown", takeOver);
      element.removeEventListener("keydown", takeOver);
    };
    const takeOver = () => {
      finish();
      remember();
    };
    const restore = () => {
      // A zero offset needs no deferred layout. Positive offsets are retried
      // by the observers when the drawer and its rows become measurable.
      if (top && !element.clientHeight) return;
      element.scrollTop = top;
      if (Math.abs(element.scrollTop - top) < 1) finish();
    };
    const content = new MutationObserver(restore);
    const resize = new ResizeObserver(restore);
    element.addEventListener("scroll", remember);
    if (top) {
      content.observe(element, { childList: true, subtree: true });
      resize.observe(element);
      element.addEventListener("wheel", takeOver, { passive: true });
      element.addEventListener("pointerdown", takeOver);
      element.addEventListener("keydown", takeOver);
    }
    restore();
    return () => {
      if (element.clientHeight) remember();
      finish();
      element.removeEventListener("scroll", remember);
      owner.rememberRailScroll(projectId, section, top);
    };
  }, [owner, projectId, section, enabled]);
  return scroll;
}

export function SessionRail({ space, label, newSessionControl, children }: SessionRailProps) {
  const work=useWork();
  const previous = useRef({ space, children });
  const [departing, setDeparting] = useState<{ space: SessionSpace; children: ReactNode } | null>(null);
  const leaving = previous.current.space === space ? departing : previous.current;
  if (previous.current.space === space) previous.current.children = children;

  useLayoutEffect(() => {
    if (previous.current.space !== space) {
      setDeparting(previous.current);
      const timeout = window.setTimeout(() => setDeparting(null), 240);
      previous.current = { space, children };
      return () => window.clearTimeout(timeout);
    }
    return undefined;
  }, [space]);

  if(work)return <div className="desk-session-body">
    {space!=="changes"&&<div className="chat-rail-new-session-region">{newSessionControl}</div>}
    <aside className="chat-session-rail change-session-rail" aria-label={label}>
      <div className="session-rail-viewport"><div className="session-rail-panel" key={space}>{children}</div></div>
    </aside>
  </div>;
  return <div className="session-space">
    <div className="chat-rail-new-session-region" data-tauri-drag-region>{newSessionControl}</div>
    <WorkspaceRail side="right" label={label}>
      <aside className="chat-session-rail change-session-rail" aria-label={label}>
        <div className="session-rail-viewport">
          {leaving && <div className="session-rail-panel session-rail-panel--leaving" inert aria-hidden="true" key={leaving.space}>{leaving.children}</div>}
          <div className={`session-rail-panel${leaving ? " session-rail-panel--entering" : ""}`} key={space}>{children}</div>
        </div>
      </aside>
    </WorkspaceRail>
  </div>;
}
