import { Concept } from "../../components/ui/Concept";
import { useEffect, useRef, useState } from "react";
import { canExplore } from "../../lib/sessionScope";
import { listen } from "../../lib/events";
import { useWorkspaceOwner } from "../../state/workspace/useWorkspaceStore";
import { useProjectScope } from "../../state/project/useProjectStore";
import type { SessionRealtimeEvent } from "../../types/sessionRealtime";
import type { AgentSession } from "../../types/session";
import { refreshSessionFamily } from "../projects/sessionNavigationRead";
import { identity, readIndex, write, type DirectionIndex, type Write } from "./data";
import { ExplorationPage, type ExplorationProps } from "./ExplorationPage";
import { FromConversation } from "./FromConversation";
import { sessionExperiment, useWorkCatalog, type Work, type WorkTarget } from "./work";
import { WorkPage, StartFromSession } from "./WorkPage";
import { observeEditTurn } from "./editProgress";
import "./exploration.scss";
import "./work.scss";

type Notice = {
  experiment?: string;
  projectId: string;
  source?: string;
  target?: string;
  space?: string;
  focus: boolean;
  agent: boolean;
};
type Location = {
  work?: WorkTarget;
  project: string;
  space: string | null;
  returnFrom?: string;
  changeId?: string;
  fromChange?: boolean;
};
const empty: DirectionIndex = { spaces: [], profiles: [], links: [] };
export function useExploration(
  project: string,
  desktop: boolean,
  zh: boolean,
  visible: boolean,
  session: AgentSession | null | undefined,
  navigate: () => void,
  select: (id: string) => void,
  adopt?: (material: import("../../types/change").Original, space?: string) => void,
  changes?: { create?: (space: string) => void; current: string | null | undefined; open: (target: import("./data").RelatedChange) => void },
  sendEdit?: ExplorationProps["sendEdit"],
  covered = false,
) {
  const owner = useWorkspaceOwner();
  const scope = useProjectScope(project || null);
  const [location, setLocation] = useState<Location>({ project, space: null });
  const [revision, refresh] = useState(0);
  const [changeRevision, refreshChanges] = useState(0);
  const [data, setData] = useState<{ project: string; index: DirectionIndex } | null>(null);
  const [error, setError] = useState(false);
  const [pending, setPending] = useState(false);
  const [notice, setNotice] = useState<Notice | null>(null);
  const opening = useRef(0);
  const spaceId = location.project === project ? location.space : null;
  const enabled = desktop && Boolean(project);
  const canSave = session && canExplore(session, project);
  const index = data?.project === project ? data.index : empty;
  const show = (id: string | null) => {
    opening.current++;
    setLocation({ project, space: id, work: id ? { shelf: "sky", space: id } : { shelf: "sky" } });
    setNotice(null);
    if (!visible || covered) navigate();
  };
  const latest = useRef({ session, show, visible });
  latest.current = { session, show, visible: visible && !covered };
  useEffect(() => {
    setNotice(null);
    setError(false);
    return () => {
      opening.current++;
    };
  }, [project]);
  useEffect(() => {
    if (!enabled) return;
    let current = true;
    setPending(true);
    void readIndex(project)
      .then((next) => {
        if (current) {
          if (!Array.isArray(next?.spaces) || !Array.isArray(next?.profiles) || !Array.isArray(next?.links)) {
            setError(true);
            return;
          }
          setData({ project, index: next });
          setError(false);
        }
      })
      .catch(() => {
        if (current) setError(true);
      })
      .finally(() => {
        if (current) setPending(false);
      });
    return () => {
      current = false;
    };
  }, [enabled, project, visible, canSave, revision, session?.id]);
  useEffect(() => {
    if (!enabled) return;
    let active = true;
    // The directory and board also consume catalog metadata outside the Space page.
    let timer: ReturnType<typeof setTimeout> | undefined;
    const invalidateCatalog = () => {
      if (!active || timer !== undefined) return;
      timer = setTimeout(() => {
        timer = undefined;
        refreshChanges((n) => n + 1);
      }, 250);
    };
    const subscriptions = [
      listen<{ projectId: string }>("sdable-change-summaries-changed", ({ payload }) => {
        if (payload?.projectId === project) invalidateCatalog();
      }),
      listen<SessionRealtimeEvent>("sdable-session-realtime", ({ payload }) => {
        if (payload.projectId === project && (payload.kind === "interaction" || payload.kind === "permission"))
          invalidateCatalog();
      }),
      listen<Notice>("sdable-exploration-updated", ({ payload }) => {
        if (!active || payload.projectId !== project || !payload.agent) return;
        refresh((n) => n + 1);
        if (
          (!payload.space && !payload.experiment) ||
          payload.source !== latest.current.session?.id ||
          latest.current.visible
        )
          return;
        if (payload.focus && payload.space) latest.current.show(payload.space);
        else setNotice(payload);
      }),
      ...["sdable-agent-turn-started", "sdable-agent-turn-finished"].map((event) =>
        listen<{ sessionId: string; session?: {projectId?: string} }>(event, ({ payload }) => {
          if (!active || (payload?.session?.projectId && payload.session.projectId !== project)) return;
          if (payload?.sessionId)
            observeEditTurn(owner, project, payload.sessionId, event === "sdable-agent-turn-started");
          if (latest.current.visible) refresh((n) => n + 1);
          else invalidateCatalog();
        }),
      ),
    ];
    return () => {
      active = false;
      clearTimeout(timer);
      for (const subscription of subscriptions) void subscription.then((stop) => stop()).catch(() => undefined);
    };
  }, [enabled, project, owner]);
  const save: Write = async (action, source) => {
    const target = await write(project, action, source);
    refresh((n) => n + 1);
    return target;
  };
  const chat = async (id: string) => {
    const call = ++opening.current;
    const current = owner.captureNavigation(project);
    await refreshSessionFamily(scope, id);
    if (call !== opening.current || !current() || owner.store.getState().selectedProjectId !== project) return;
    setLocation(previous => ({ ...previous, returnFrom: id }));
    select(id);
  };
  const changeId = location.changeId;
  useEffect(() => {
    if (changeId && changes?.current !== changeId)
      setLocation((current) =>
        current.changeId === changeId ? { project: current.project, space: current.space } : current,
      );
  }, [changes?.current, changeId]);
  const current: WorkTarget =
    location.project === project && location.work
      ? location.work
      : spaceId
        ? { shelf: "sky", space: spaceId }
        : { shelf: "recent" };
  const go = (work: WorkTarget) => {
    opening.current++;
    setLocation({ project, space: work.space ?? null, work });
    setNotice(null);
    if (!visible || covered) navigate();
  };
  const catalog = useWorkCatalog(
    project,
    enabled,
    revision + changeRevision,
    current,
    visible,
    canSave ? session?.id : undefined,
    changes?.current,
    go,
    chat,
    changes?.open,
  );
  const experimentNotice = notice?.projectId === project && notice.source && notice.experiment
    ? { session: notice.source, experiment: notice.experiment } : undefined;
  const work: Work = {
    ...catalog, project, index, zh, current, go, save, experimentNotice, createChange: changes?.create,
    spaceRead: error ? "failed" : data?.project === project ? "ready" : "pending",
    retry: () => refresh((n) => n + 1),
  };
  const origin = index.spaces.find(item => item.id === current.space && !item.archived);
  const adoptHere: ExplorationProps["adopt"] = adopt && origin ? material => adopt(material, origin.id) : adopt;
  const saved = notice?.projectId === project && notice.source === session?.id ? notice.space : null;
  const canReturn = !visible && location.project === project && spaceId && session && location.returnFrom === session.id;
  const backFromChange =
    spaceId && changeId && changeId === changes?.current
      ? () => {
          setLocation({ project, space: spaceId, fromChange: true });
          setNotice(null);
          navigate();
        }
      : undefined;
  return {
    work,
    inSpace: visible && !!spaceId,
    open: enabled ? () => show(null) : undefined,
    back: canReturn ? () => show(spaceId) : backFromChange,
    action:
      enabled && canSave && session ? (
        <ConversationActions key={session.id} work={work} session={session} saved={saved} onDismiss={() => setNotice(null)} />
      ) : null,
    body:
      visible &&
      (current.experiment ||
        ["guide", "recent", "trials", "artifacts"].includes(current.shelf)) ? (
        <WorkPage key={project + ":" + current.shelf} work={work} adopt={adoptHere} chat={chat} sendEdit={sendEdit} />
      ) : visible ? (
        <ExplorationPage
          adopt={adoptHere}
          fromChange={!!location.fromChange}
          change={
            changes && spaceId
              ? (target) => {
                  setLocation({ project, space: spaceId, changeId: target.id });
                  changes.open(target);
                }
              : undefined
          }
          key={project + current.shelf}
          project={project}
          index={index}
          zh={zh}
          open={spaceId}
          show={show}
          pending={pending || data?.project !== project}
          error={error}
          retry={() => refresh((n) => n + 1)}
          revision={revision + changeRevision}
          chat={chat}
          sendEdit={sendEdit}
          save={save}
        />
      ) : null,
  };
}

export function ConversationActions({ work, session, saved, onDismiss }: {
  work: Work;
  session: AgentSession;
  saved: string | null | undefined;
  onDismiss: () => void;
}) {
  const { zh, index } = work;
  const experiment = sessionExperiment(work, session.id);
  const linked = index.links.find((link) => link.session === session.id)?.space;
  const recent = index.spaces.find((row) => row.id === saved);
  const show = (id: string) => work.open("space", id);
  return (
    <div className="explore-chat">
      {(work.error || work.spaceRead === "failed") && (
        <button type="button" onClick={work.retry}>
          {zh ? "重新读取实验和空间" : "Reload experiments and spaces"}
        </button>
      )}
      {experiment && (
        <button type="button" onClick={() => work.open("experiment", experiment.id)}>
          <Concept display="icon" kind="experiment" />
          {zh ? "打开实验" : "Open experiment"} · {experiment.title}
        </button>
      )}
      <StartFromSession work={work} session={session.id} linked={linked} />
      {recent && recent.id !== linked && (
        <span role="status">
          <button type="button" onClick={() => show(recent.id)}>
            <Concept display="icon" kind="space" />
            {zh ? "已保存到空间" : "Saved to space"} · {recent.title} / {identity(index, recent.owner, zh)}
          </button>
          <button type="button" aria-label={zh ? "关闭" : "Close"} onClick={onDismiss}>
            ×
          </button>
        </span>
      )}
      <FromConversation zh={zh} session={session} index={index} linked={linked} show={show} save={work.save} />
    </div>
  );
}
