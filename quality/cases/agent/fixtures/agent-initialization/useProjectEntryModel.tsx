import { useProjectEntryModel as useFixtureModel } from "./model";
import { groupProjectEntryModelFixture } from "../../../application/fixtures/project-entry-model";
export function useProjectEntryModel() { return groupProjectEntryModelFixture(useFixtureModel()); }
