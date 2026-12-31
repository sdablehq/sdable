import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "../../lib/desktopInvoke";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { listen } from "../../lib/events";

export type Source = { event: string; revision: number; speaker: "user" | "agent" };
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
  parent?: string | null;
  position?: number;
  offset?: number;
  sequence?: number;
};
export function origin(p: Point) {
  const first = p.sources[0]?.speaker ?? "user";
  return p.sources.some((s) => s.speaker !== first) ? "both" : first;
}

export function sourceOrder(a: Point, b: Point) {
  return (
    (a.position ?? 0) - (b.position ?? 0) || (a.offset ?? 0) - (b.offset ?? 0) || (a.sequence ?? 0) - (b.sequence ?? 0)
  );
}

export function threads(points: Point[]) {
  const roots: Point[][] = [];
  const membership = new Map<string, Point[]>();
  for (const point of points) {
    const chain = point.parent && membership.get(point.parent);
    if (chain) {
      chain.push(point);
      membership.set(point.id, chain);
    } else {
      const group = [point];
      roots.push(group);
      membership.set(point.id, group);
    }
  }
  return roots;
}

export function groupThreads(chains: Point[][]) {
  const byTopic = new Map<string, Point[][]>();
  const loose: Point[][] = [];
  for (const chain of chains) {
    const ids = new Set(chain.flatMap(point => point.topics));
    if (!ids.size) loose.push(chain);
    for (const id of ids) {
      const members = byTopic.get(id);
      if (members) members.push(chain);
      else byTopic.set(id, [chain]);
    }
  }
  return { byTopic, loose };
}

export type Topic = {
  id: string;
  title: string;
  summary: string;
  members: string[];
  revision: number;
  prior: { title: string; summary: string }[];
};
export type Scope = {
  project: string;
  session?: string | undefined;
  openSession?: ((session: string) => Promise<void>) | undefined;
  zh: boolean;
};
type Work = { kind: "experiment" | "space" | "change"; id: string; title: string };
export type Library = {
  points: Point[];
  topics: Topic[];
  discrete: string[];
  work: Work[];
  independent: boolean;
  available?: boolean;
  observing?: boolean;
  status: { state: string; count: number }[];
};
export type Message = Source & { text: string; position: number };
export type Page = { messages: Message[]; next: number | null };

export function messages(projectId: string, sessionId: string, before?: number, event?: string) {
  return invoke<Page>("read_project_ideas", { projectId, sessionId, kind: "messages", before, event });
}

export function useLibrary({ project, session }: Scope, active = true) {
  const runtime = useApplicationStore((state) => state.intents.projection);
  const [data, setData] = useState<Library>();
  const [failed, setFailed] = useState(false);
  const [writing, setWriting] = useState(false);
  const sequence = useRef(0);
  const activity = useRef<{ observing: boolean } | null>(null);
  const reload = useCallback(async () => {
    const id = ++sequence.current;
    const before = activity.current;
    try {
      const value = await invoke<Library>("read_project_ideas", {
        projectId: project,
        sessionId: session,
        kind: "library",
      });
      if (sequence.current === id) {
        if (activity.current && before !== activity.current) value.observing = activity.current.observing;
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
    if (session)
      listeners.push(
        listen<{ projectId: string; sessionId: string; observing: boolean }>(
          "sdable-observation-activity",
          ({ payload }) => {
            if (!live || payload?.projectId !== project || payload.sessionId !== session) return;
            activity.current = { observing: payload.observing };
            setData((previous) => (previous ? { ...previous, observing: payload.observing } : previous));
          },
        ),
      );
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
