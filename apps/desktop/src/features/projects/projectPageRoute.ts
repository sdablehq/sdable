import type { SessionSpace } from "../../types/session";
import type { DeliveryPage, ProjectWorkspaceView } from "../../types/project";
import type { SettingsSection } from "../settings/SettingsWorkspace";

export type ProjectPageRoute = {
  space: SessionSpace;
  view: ProjectWorkspaceView;
  returnTo?: DeliveryPage;
  settingsSection: SettingsSection;
};
export type ProjectPageDestination = { space: SessionSpace; section?: SettingsSection }
  | { space: "changes"; view: DeliveryPage };

export function isDeliveryPage(view: ProjectWorkspaceView): view is DeliveryPage {
  return view === "board" || view === "allChanges" || view === "cancelled";
}

export const initialProjectPageRoute: ProjectPageRoute = { space: "changes", view: "board", settingsSection: "agents" };

export function navigateProjectPage(current: ProjectPageRoute, destination: ProjectPageDestination): ProjectPageRoute {
  if ("view" in destination) return { space: "changes", view: destination.view, settingsSection: current.settingsSection };
  return { space: destination.space === "guide" ? "changes" : destination.space, view: "board", settingsSection: destination.section ?? current.settingsSection };
}

export function projectPageWithView(current: ProjectPageRoute, view: ProjectWorkspaceView, chatSpace?: SessionSpace | null): ProjectPageRoute {
  const space = view === "chat" ? chatSpace ?? current.space
    : view === "board" ? (current.space === "guide" ? "changes" : current.space) : "changes";
  const route = { space, view, settingsSection: current.settingsSection };
  if (view !== "detail" && view !== "preview") return route;
  const returnTo = current.space === "changes" && isDeliveryPage(current.view) ? current.view : current.returnTo ?? "board";
  return { ...route, returnTo };
}

export function projectPageSurfaces(route: ProjectPageRoute) {
  return {
    activeSessionSpace: route.space === "guide" && route.view === "board" ? "changes" : route.space,
    workspaceView: route.view,
    settingsSection: route.settingsSection,
    settingsOpen: route.space === "settings" && route.view === "board",
    behaviorPanel: route.space === "specs" || route.space === "principles" ? route.space : null,
  };
}
