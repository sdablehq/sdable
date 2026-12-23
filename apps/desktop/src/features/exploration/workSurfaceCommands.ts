import { invoke } from "../../lib/desktopInvoke";

export type SurfaceSelection = {
  projectId: string;
  space: string;
  zh: boolean;
  items: { id: string; kind: "workspace" | "artifact" }[];
  selected: string;
};

export const openWorkSurface = (selection: SurfaceSelection) =>
  invoke<void>("open_work_surface", { selection: { ...selection, token: crypto.randomUUID() } });
