import { createContext, useContext, type ReactNode } from "react";
import { useWorkRoundProjection, type WorkRoundControl } from "./useWorkRoundProjection";

export const WorkRoundControlContext = createContext<WorkRoundControl | null>(null);

export function useWorkRoundControl() {
  const control = useContext(WorkRoundControlContext);
  if (!control) throw new Error("WorkRound controls require the Change workspace scope");
  return control;
}

export function useOptionalWorkRoundControl() {
  return useContext(WorkRoundControlContext);
}

export function WorkRoundControlProvider({ projectId, changeId, revision, stage, chatVisible, children }: {
  projectId: string;
  changeId: string;
  revision: number;
  stage: string;
  chatVisible: boolean;
  children: ReactNode;
}) {
  const control = useWorkRoundProjection(projectId, changeId, revision, stage, chatVisible);
  return <WorkRoundControlContext.Provider value={control}>{children}</WorkRoundControlContext.Provider>;
}
