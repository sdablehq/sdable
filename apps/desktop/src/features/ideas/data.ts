import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "../../lib/desktopInvoke";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { listen } from "../../lib/events";

export type Source = { event: string; revision: number; speaker: "user" | "agent"; quote: string };
export type Point = {
  id: string;
  body: string;
  session: string;
  sessionTitle: string | null;
  revision: number;
  recorder: string;
  sources: Source[];
  created: number;
  topics: string[];
  related: string[];
  prior: string[];
};
export type Topic = {
  id: string;
  title: string;
  summary: string;
  members: string[];
  revision: number;
  prior: { title: string; summary: string }[];
};
export type Scope = { project: string; session?: string | undefined; zh: boolean };
type Work = { kind: "experiment" | "space" | "change"; id: string; title: string };
export type Library = {
  points: Point[];
  topics: Topic[];
  discrete: string[];
  work: Work[];
  independent: boolean;
  available?: boolean;
  status: { state: string; count: number }[];
};
export type Message = Omit<Source, "quote"> & { text: string; position: number };
export type Page = { messages: Message[]; next: number | null };

export function messages(projectId: string, sessionId: string, before?: number, event?: string) {
  return invoke<Page>("read_project_ideas", { projectId, sessionId, kind: "messages", before, event });
}

export function useLibrary({ project, session }: Scope, active = true) {
  const runtime = useApplicationStore(state => state.intents.projection);
  const [data, setData] = useState<Library>();
  const [failed, setFailed] = useState(false);
  const [writing, setWriting] = useState(false);
  const sequence = useRef(0);
  const reload = useCallback(async () => {
    const id = ++sequence.current;
    try {
      const value = await invoke<Library>("read_project_ideas", {
        projectId: project,
        sessionId: session,
        kind: "library",
      });
      if (sequence.current === id) {
        setData(value);
        setFailed(false);
      }
    } catch {
      if (sequence.current === id) {
        setData(undefined);
        setFailed(true);
      }
    }
  }, [project, session]);
  useEffect(() => {
    if (!active) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const refresh = () => {
      if (!live || timer !== undefined) return;
      timer = setTimeout(() => {
        timer = undefined;
        if (live) void reload();
      }, 80);
    };
    const listeners = [
      ...["sdable-ideas-updated", "sdable-exploration-updated", "sdable-change-summaries-changed"].map((event) =>
        listen<{ projectId: string }>(event, ({ payload }) => {
          if (payload?.projectId === project) refresh();
        }),
      ),
      listen<{ sessionId: string; session?: { projectId?: string } }>("sdable-agent-turn-finished", ({ payload }) => {
        if (payload?.session?.projectId && payload.session.projectId !== project) return;
        if (!session || session === payload?.sessionId) refresh();
      }),
    ];
    void Promise.allSettled(listeners).then(() => {
      if (live) void reload();
    });
    return () => {
      live = false;
      clearTimeout(timer);
      sequence.current++;
      for (const stop of listeners)
        void stop.then(
          (unlisten) => unlisten(),
          () => {},
        );
    };
  }, [active, reload, project, session, runtime]);
  const submit = async (action: object, source = session) => {
    if (writing) return false;
    setWriting(true);
    try {
      await invoke("update_project_ideas", {
        projectId: project,
        sessionId: source,
        request: crypto.randomUUID(),
        action,
      });
      await reload();
      return true;
    } catch {
      await reload();
      return false;
    } finally {
      setWriting(false);
    }
  };
  return { data, failed, writing, reload, submit };
}

export type Controller = ReturnType<typeof useLibrary>;
