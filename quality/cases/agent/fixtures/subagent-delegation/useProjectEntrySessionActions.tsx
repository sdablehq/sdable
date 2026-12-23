import { projectEntrySessionActionsFixture } from "../../../application/fixtures/project-entry-actions";
import type { SubagentModelState } from "./useProjectEntryModel";
declare const window: Window & { patchModel: (patch: Partial<SubagentModelState>) => void };

export const useProjectEntrySessionActions = () =>
  projectEntrySessionActionsFixture({
    selectRailSession: (_changeId, sessionId, subagent) => {
      window.patchModel({ sessionId, subagent });
    },
  });
