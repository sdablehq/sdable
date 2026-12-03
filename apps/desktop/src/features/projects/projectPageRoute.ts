import type { SessionSpace } from "../../types/session";
import type { ProjectWorkspaceView } from "../../types/project";
import type { SettingsSection } from "../settings/SettingsWorkspace";

export type ProjectPageRoute = {
  space: SessionSpace;
  view: ProjectWorkspaceView;
  settingsSection: SettingsSection;
};
export type ProjectPageDestination = { space: SessionSpace; section?: SettingsSection };
export const initialProjectPageRoute: ProjectPageRoute = { space: "changes", view: "board", settingsSection: "agents" };

export function navigateProjectPage(current: ProjectPageRoute, destination: ProjectPageDestination): ProjectPageRoute {
  return { space: destination.space === "guide" ? "changes" : destination.space, view: "board", settingsSection: destination.section ?? current.settingsSection };
}

export function projectPageWithView(current: ProjectPageRoute, view: ProjectWorkspaceView, chatSpace?: SessionSpace | null): ProjectPageRoute {
  const space = view === "chat" ? chatSpace ?? current.space
    : view === "board" ? (current.space === "guide" ? "changes" : current.space) : "changes";
  return { ...current, space, view };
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
