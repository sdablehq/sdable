import type {AgentMessageUpdate,AgentTurn} from "@desktop/types/session";
import type {View} from "./entry";
declare const window: Window & {reads:{id:string;resolve:(value:AgentTurn[])=>void;reject:(reason:unknown)=>void}[];setView:(patch:Partial<View>)=>void;deliver:(update:AgentMessageUpdate)=>void;begin:()=>void};
export const fixture=window;
