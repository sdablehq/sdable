import type * as Desktop from "@desktop/lib/desktop";
import type {AgentTurn} from "@desktop/types/session";
import {sessionRealtimeSnapshot} from "../../../../fixtures/data/session-realtime";
import {fixture} from "./state";
export const listAgentTurns:typeof Desktop.listAgentTurns=(id)=>new Promise<AgentTurn[]>((resolve,reject)=>fixture.reads.push({id,resolve,reject}));
export async function listSessionMessages() { return {messages:[],paused:false,error:null}; }
export async function readSessionRealtimeSnapshot() { return sessionRealtimeSnapshot({ epoch: "fixture",}); }
export async function warmAgentSession() {}
export function enqueueSessionMessage() { throw Error('unexpected queue enqueue'); }
export function processSessionInteraction() { throw Error('unexpected interaction processing'); }
export function readAgentContent() { throw Error('unexpected content read'); }
export function readAgentMessageParts() { throw Error('unexpected part read'); }
export async function getAgentPermissionAttention() { return []; }
export function isDesktopShellAvailable() { return true; }
export async function getProjectionInvalidationRevision() { return 0; }
export async function getAgentInteraction() { return null; }
export function reviseSessionMessage() { throw Error('unexpected queue mutation'); }
export function resumeSessionMessages() { throw Error('unexpected queue resume'); }
export function respondAgentInteraction() { throw Error('unexpected interaction'); }
export function openAgentInteractionUrl() { throw Error('unexpected navigation'); }
