import { useLayoutEffect, useRef } from "react";
import { useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { ChangeListPage } from "../../types/project";
import { isChangeListPage } from "./projectPageRoute";
import type { SessionSpace } from "../../types/session";
import type { Work, WorkTarget } from "../exploration/work";
import { workSections } from "./workSections";

export const sections = ["home", ...workSections, "book"] as const;
export type Section = (typeof sections)[number];
export type DeskRoot = Section | "settings";

export type WorkspacePlace =
  | { view: "detail" | "preview"; change: string; returnTo: ChangeListPage }
  | { view: "creation" };
type Place =
  | WorkspacePlace
  | { view: "work"; target: WorkTarget }
  | { view: ChangeListPage }
  | { view: "handbook"; panel: "specs" | "principles" };

type Props = {
  project: string;
  area: SessionSpace;
  work: Work | undefined;
  exploring: boolean;
  openChangeList: (view: ChangeListPage) => void;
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

export function deskRoot(area: SessionSpace, target?: WorkTarget): DeskRoot {
  if (target) return sectionForWork(target);
  if (area === "settings") return "settings";
  return area === "changes" ? "ship" : "book";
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
// ProjectDesk is keyed by the project's opening. Peeks never commit a location.
export function useDeskLocation({
  project,
  area,
  work,
  exploring,
  openChangeList,
  book,
  resume,
}: Props) {
  const { view, returnTo = "board" } = useWorkspaceValue(project, (state) => state.route);
  const change = useWorkspaceValue(project, (state) => state.selectedChangeId);
  const current = work?.current;
  const active = deskRoot(area, exploring ? current : undefined);
  const history = useRef<Partial<Record<Section, Place>>>({});

  useLayoutEffect(() => {
    if (active === "settings") return;
    if (exploring && current) history.current[active] = { view: "work", target: current };
    else if (view === "creation") history.current[active] = { view };
    else if ((view === "detail" || view === "preview") && change) history.current[active] = { view, change, returnTo };
    else if (area === "principles" || area === "specs") history.current.book = { view: "handbook", panel: area };
    else if (isChangeListPage(view)) history.current.ship = { view };
  }, [active, area, change, current, exploring, returnTo, view]);

  function enter(section: Section) {
    const place = history.current[section];
    if (place) {
      switch (place.view) {
        case "board":
        case "allChanges":
        case "cancelled":
          return openChangeList(place.view);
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
        return openChangeList("board");
      case "book":
        return book("principles");
    }
  }

  return {
    active,
    enter,
    changeId: isChangeListPage(view) || exploring ? null : change,
  };
}
