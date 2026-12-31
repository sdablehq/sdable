import { useEffect, useRef, type RefObject } from "react";
import { messages, type Source } from "./data";

type Destination = {
  project: string;
  session: string;
  event: string;
  finish: (ok: boolean) => void;
};
let pending: Destination | undefined;
const requests = new EventTarget();

export async function returnToSource(
  project: string,
  session: string,
  source: Source,
  openSession?: (id: string) => Promise<void>,
) {
  const page = await messages(project, session, undefined, source.event);
  if (!page.messages.some((m) => m.event === source.event && m.revision === source.revision)) return false;
  await openSession?.(session);
  pending?.finish(false);
  return new Promise<boolean>((resolve) => {
    const destination: Destination = {
      project,
      session,
      event: source.event,
      finish(ok) {
        if (pending !== destination) return;
        pending = undefined;
        clearTimeout(timeout);
        resolve(ok);
      },
    };
    const timeout = window.setTimeout(() => destination.finish(false), 15000);
    pending = destination;
    requests.dispatchEvent(new Event("locate"));
  });
}

type Reading = {
  project: string;
  session?: string | undefined;
  active: boolean;
  viewport: RefObject<HTMLDivElement | null>;
  ids: readonly string[];
  hasEarlier: boolean;
  loadingEarlier: boolean;
  load?: (() => Promise<boolean>) | undefined;
};

export function useIdeaSourceNavigation(reading: Reading) {
  const current = useRef(reading);
  current.current = reading;
  const { project, session, active } = reading;
  useEffect(() => {
    if (!session || !active) return;
    let frame = 0;
    let closed = false;
    const locate = () => {
      const target = pending;
      if (!target || target.project !== project || target.session !== session) return;
      cancelAnimationFrame(frame);
      let previous: string | undefined;
      let scrolling = false;
      const step = () => {
        if (closed || pending !== target) return;
        const { viewport, ids, loadingEarlier, hasEarlier, load } = current.current;
        const element = viewport.current;
        if (!element || element.hasAttribute("data-restoring-reading") || !ids.length) {
          frame = requestAnimationFrame(step);
          return;
        }
        if (ids.includes(target.event)) {
          if (!scrolling) {
            scrolling = true;
            element.dispatchEvent(new CustomEvent("sdable-navigate-message", { detail: target.event }));
          }
          const row = Array.from(
            element.querySelectorAll<HTMLElement>("[data-reading-message]:not([data-window-placeholder])"),
          ).find((node) => node.dataset.readingMessage === target.event);
          if (row) {
            row.scrollIntoView({ block: "nearest", behavior: "instant" });
            row.setAttribute("data-idea-source", "true");
            window.setTimeout(() => row.removeAttribute("data-idea-source"), 1600);
            target.finish(true);
            return;
          }
        } else if (!loadingEarlier) {
          if (!hasEarlier || !load) return target.finish(false);
          if (previous !== ids[0]) {
            previous = ids[0];
            void load().then(
              (ok) => {
                if (!ok) target.finish(false);
                else if (!closed && pending === target) frame = requestAnimationFrame(step);
              },
              () => target.finish(false),
            );
            return;
          }
        }
        frame = requestAnimationFrame(step);
      };
      frame = requestAnimationFrame(step);
    };
    requests.addEventListener("locate", locate);
    locate();
    return () => {
      closed = true;
      cancelAnimationFrame(frame);
      requests.removeEventListener("locate", locate);
    };
  }, [active, project, session]);
}
