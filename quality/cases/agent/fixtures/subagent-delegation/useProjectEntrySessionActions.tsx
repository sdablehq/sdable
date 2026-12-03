import { projectEntrySessionActionsFixture } from "../../../application/fixtures/project-entry-actions";
export const useProjectEntrySessionActions = () =>
  projectEntrySessionActionsFixture({ selectRailSession: () => {} });
