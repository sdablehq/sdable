import type {InvokeArgs} from "@tauri-apps/api/core";
import type {AgentInitializationState,AgentMetadataCache} from "@desktop/types/session";
import type {ChatDraft} from "@desktop/features/projects/useAgentSessionRuntime";
import type {useProjectEntrySessionActions} from "@desktop/features/projects/useProjectEntrySessionActions";
import type {State} from "./model";
declare const window: Window & {calls:{command:string;args:InvokeArgs|undefined}[];configured:number;globalReports:{errorId:string|null;severity:string}[];closeSettings:()=>void;patch:(patch:Partial<State>)=>void;setStates:(states:Record<string,AgentInitializationState>)=>void;bind:()=>void;draft:ChatDraft|null;catalog:AgentMetadataCache;runtimeSelection:{effort:string;tier:string|null};finish:()=>void;fail:()=>void;submitDraft:ReturnType<typeof useProjectEntrySessionActions>["submitPendingAgentMessage"]};
export const fixture=window;
