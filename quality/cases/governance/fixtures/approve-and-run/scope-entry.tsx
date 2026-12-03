import "@desktop/styles/app.scss";
import "@desktop/styles/appearance.scss";
import "@desktop/styles/button-surfaces.scss";
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { ProjectEntry } from "@desktop/features/projects/ProjectEntry";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { installScenarioStubIfRequested } from "@desktop/lib/scenarioPreview";
import { installApplicationErrorReporting } from "@desktop/lib/applicationErrorReporting";
import type { Project } from "@desktop/types/project";

installScenarioStubIfRequested();
installApplicationErrorReporting();
const project: Project = { id: "project:evidence-long", name: "第一个项目", sourcePath: "/fixture/first", managementPath: "/fixture/first/.sdable", sdablePath: "/fixture/first/.sdable", gitStatus: "existing", available: true };
const second: Project = { ...project, id: "project:second", name: "第二个项目", sourcePath: "/fixture/second", managementPath: "/fixture/second/.sdable", sdablePath: "/fixture/second/.sdable" };

function ScopeFixture() {
  const [selected, setSelected] = useState<Project | null>(project);
  Object.assign(window, { selectConfirmationProject: () => setSelected(second) });
  return <div className="app-shell app-shell--workspace"><ProjectEntry selectedProject={selected} onProjectSelected={setSelected} /></div>;
}
createRoot(document.getElementById("root")!).render(<ErrorNotifications><ScopeFixture /></ErrorNotifications>);
