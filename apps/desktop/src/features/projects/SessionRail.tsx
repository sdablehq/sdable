import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import type { SessionSpace } from "../../types/session";

type SessionRailProps = {
  space: SessionSpace;
  label: string;
  newSessionControl: ReactNode;
  children: ReactNode;
};

export function SessionRail({ space, label, newSessionControl, children }: SessionRailProps) {
  const previous = useRef({ space, children });
  const [departing, setDeparting] = useState<{ space: SessionSpace; children: ReactNode } | null>(null);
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

  return <aside className="chat-session-rail change-session-rail" aria-label={label}>
    <div className="chat-rail-new-session-region">{newSessionControl}</div>
    <div className="session-rail-viewport">
      {departing && <div className="session-rail-panel session-rail-panel--leaving" aria-hidden="true" key={`leaving-${departing.space}`}>{departing.children}</div>}
      <div className={`session-rail-panel${departing ? " session-rail-panel--entering" : ""}`} key={space}>{children}</div>
    </div>
  </aside>;
}
