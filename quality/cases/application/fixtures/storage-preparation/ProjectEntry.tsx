import type { ComponentProps } from "react";
import type { ProjectEntry as RealEntry } from "@desktop/features/projects/ProjectEntry";
declare const window: Window &
  typeof globalThis & { chooseProject: (id: string, suffix?: string) => void };

import { useEffect } from "react";
export function ProjectEntry({
  selectedProject,
  onProjectSelected,
  openingIdentity,
  onOpeningRead,
}: ComponentProps<typeof RealEntry>) {
  useEffect(() => {
    if (!selectedProject || !openingIdentity) return;
    for (const read of [
      "workspace",
      "semantics",
      "Draft",
      "Running",
      "Ready",
      "Done",
    ] as const)
      onOpeningRead?.({ identity: openingIdentity, read, error: null });
  }, [selectedProject?.id, openingIdentity?.attempt]);
  const choose = (id: string, suffix = "") =>
    onProjectSelected({
      id,
      name: id,
      sourcePath: "/source/" + id + suffix,
      managementPath: "/managed/" + id + suffix,
      sdablePath: "/source/" + id + suffix + "/.sdable",
      gitStatus: "existing",
      available: true,
    });
  window.chooseProject = choose;
  return (
    <main data-testid="business-entry">
      {selectedProject ? (
        <span data-testid="workspace">Workspace {selectedProject.name}</span>
      ) : (
        <>
          <button onClick={() => choose("A")}>Open A</button>
          <button onClick={() => choose("B")}>Open B</button>
        </>
      )}
    </main>
  );
}
