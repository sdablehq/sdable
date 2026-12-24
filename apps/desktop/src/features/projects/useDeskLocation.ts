import { useLayoutEffect, useRef } from "react";
import type { ChatSurfaceState } from "../../state/workspace/workspaceStore";
import { useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { SessionSpace } from "../../types/session";
import type { Work, WorkTarget } from "../exploration/work";
import { workSections } from "./workSections";

export const sections = ["home", ...workSections, "book"] as const;
export type Section = (typeof sections)[number];
export type DeskRoot = Section | "settings";

export type WorkspacePlace =
  | { view: "chat"; area: SessionSpace; change: string | null; surface: Exclude<ChatSurfaceState, { kind: "closed" }> }
  | { view: "detail" | "preview"; change: string }
  | { view: "creation" };
type Place =
  | WorkspacePlace
  | { view: "work"; target: WorkTarget }
  | { view: "board"; list: boolean; cancelled: boolean }
  | { view: "handbook"; panel: "specs" | "principles" };

type Props = {
  project: string;
  area: SessionSpace;
  work: Work | undefined;
  exploring: boolean;
  listOpen: boolean;
  cancelled: boolean;
  board: (view: "current" | "cancelled") => void;
  all: () => void;
  book: (panel: "specs" | "principles") => void;
  resume: ((place: WorkspacePlace) => boolean) | undefined;
};

function sectionForWork(target: WorkTarget): Section {
  if (target.space) return "space";
  switch (target.shelf) {
    case "guide":
      return "book";
    case "sky":
    case "all":
    case "profiles":
    case "archived":
      return "space";
    case "trials":
    case "artifacts":
      return "try";
    default:
      return "home";
  }
}

function availableTarget(target: WorkTarget, work: Work): WorkTarget {
  const { space, experiment, version } = target;
  if (space && !work.index.spaces.some((item) => item.id === space)) return { shelf: "sky" };
  if (!experiment || work.loading || work.error) return target;
  const item = work.catalog.experiments.find((e) => e.id === experiment);
  if (item && (version ? item.versions.some((v) => v.id === version && v.available) : item.finished === null))
    return target;
  return space ? { shelf: "sky", space } : { shelf: version ? "artifacts" : "trials" };
}

// Remember destinations, never callbacks, rendered trees or a parallel copy of the catalog.
// ProjectBoard is keyed by the project's opening. Peeks never commit a location.
export function useDeskLocation({
  project,
  area,
  work,
  exploring,
  listOpen,
  cancelled,
  board,
  all,
  book,
  resume,
}: Props) {
  const { view } = useWorkspaceValue(project, (state) => state.route);
  const change = useWorkspaceValue(project, (state) => state.selectedChangeId);
  const surface = useWorkspaceValue(project, (state) => state.chatSurface);
  const current = work?.current;
  const active: DeskRoot =
    exploring && current
      ? sectionForWork(current)
      : area === "settings"
        ? "settings"
        : area !== "changes"
          ? "book"
          : view === "chat" && !change
            ? "home"
            : "ship";
  const history = useRef<Partial<Record<Section, Place>>>({});

  useLayoutEffect(() => {
    if (active === "settings") return;
    if (exploring && current) history.current[active] = { view: "work", target: current };
    else if (view === "chat" && surface.kind !== "closed") history.current[active] = { view, area, change, surface };
    else if (view === "creation") history.current[active] = { view };
    else if ((view === "detail" || view === "preview") && change) history.current[active] = { view, change };
    else if (area === "principles" || area === "specs") history.current.book = { view: "handbook", panel: area };
    else if (view === "board") history.current.ship = { view, list: listOpen, cancelled };
  }, [active, area, cancelled, change, current, exploring, listOpen, surface, view]);

  function enter(section: Section) {
    const place = history.current[section];
    if (place) {
      switch (place.view) {
        case "board":
          if (place.list && !place.cancelled) all();
          else board(place.cancelled ? "cancelled" : "current");
          return;
        case "handbook":
          return book(place.panel);
        case "work":
          if (work) return work.go(availableTarget(place.target, work));
          break;
        default:
          if (resume?.(place)) return;
      }
    }
    switch (section) {
      case "home":
        return work?.go({ shelf: "recent" });
      case "try":
        return work?.go({ shelf: "trials" });
      case "space":
        return work?.go({ shelf: "sky" });
      case "ship":
        return board("current");
      case "book":
        return book("principles");
    }
  }

  return {
    active,
    enter,
    changeId: view === "board" || exploring ? null : change,
    chatId: view === "chat" && surface.kind === "established" ? surface.sessionId : null,
  };
}
