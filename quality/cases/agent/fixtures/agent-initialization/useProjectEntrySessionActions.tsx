import {useProjectEntrySessionActions as actual} from "@desktop/features/projects/useProjectEntrySessionActions.tsx";
import {fixture} from "./state";
export function useProjectEntrySessionActions(scope:Parameters<typeof actual>[0]) {const result=actual(scope);fixture.submitDraft=result.submitPendingAgentMessage;return result;}
