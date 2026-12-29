import {useEffect,useMemo,useRef,useState} from "react";
import {locales} from "@desktop/i18n/locales";
import {useAgentSessionRuntime} from "@desktop/features/projects/useAgentSessionRuntime";
import type {AgentMetadataCache,AgentInitializationState,AgentIntegrationDefinition} from "@desktop/types/session";
import type {IntentProjection} from "@desktop/types/agentIntent";
import {intentFixture} from "../../../../fixtures/data/intent";
import {projectEntryModelFixture,type ProjectEntryFixtureModel} from "../../../application/fixtures/project-entry-model";
import {agentModelFixture,agentSessionFixture,agentDefinitionFixture,agentMetadataEntryFixture,agentProbeFixture,agentConnectionLayersFixture,changeRuntimeFixture} from "../../../../fixtures/data/domain-data";
import {fixture} from "./state";
import {projectScopes} from "@desktop/lib/desktop";
import {publishSessionTurn,updateSessionData} from "@desktop/state/project/sessionState";
import {applicationStore} from "@desktop/state/application/applicationStore";
import {refreshAgentCatalog} from "@desktop/features/settings/useApplicationAgents";
const noop=()=>{};
const option=agentModelFixture({id:"saved-model",name:"Saved Model",supportedReasoningEfforts:["medium","high"],supportedServiceTiers:["fast"],inputModalities:["text","image"],defaultReasoningEffort:null});
const target=(agent:string)=>({agent,model:"saved-model",reasoningEffort:agent==="opencode"?"medium":"high",serviceTier:agent==="opencode"?null:"fast",managedExecutionPermission:"requestApproval" as const,runtimeFingerprint:{agent,runtime:"acp"}});
const session=agentSessionFixture({id:"session-a",projectId:"project-a",subject:null,sessionSpace:"changes",trigger:"changesNewSession",adapter:"opencode",title:"Existing conversation",status:"disconnected",model:"saved-model"});
const failure={code:90808,message:"Agent model discovery timed out",data:{errorId:"same-source-error",module:"system",scenario:"processExecutionTimedOut",technicalDetail:"Agent model discovery timed out after 30 seconds",context:{adapter:"opencode",phase:"modelDiscovery",timeoutMs:30000},sources:[],handlingErrors:[]}};
export type State={states:Record<string,AgentInitializationState>;surface:ProjectEntryFixtureModel["chatSurface"];running:boolean;behavior:ProjectEntryFixtureModel["behaviorPanel"];change:ProjectEntryFixtureModel["selectedChange"];view:ProjectEntryFixtureModel["workspaceView"]};
export function useProjectEntryModel():ProjectEntryFixtureModel {
 const [settingsOpen,setSettingsOpen]=useState(false);
 fixture.closeSettings=()=>setSettingsOpen(false);
 const projectScope=useMemo(()=>projectScopes.scope("project-a"),[]);
 const [state,setState]=useState<State>({states:{opencode:"initializing",codex:"unconfigured"},surface:{kind:"closed"},running:false,behavior:null,change:null,view:"chat"});
 useEffect(()=>{
  updateSessionData(projectScope,current=>({...current,activeTurns:state.running?{[session.id]:{sessionId:session.id,streamSessionId:session.id,startedAtMs:1,requestedTurnId:"fixture-turn"}}:{}}));
  const revision=(projectScope.store.getState().sessions.turns[session.id]?.latest?.revision??0)+1;
  publishSessionTurn(projectScope,{id:"fixture-turn",sessionId:session.id,eventId:"history",status:state.running?"running":"completed",phase:state.running?"streaming":"terminal",permissionMode:null,model:session.model,reasoningEffort:null,serviceTier:null,actionExecutionId:null,inputFingerprint:null,outcome:null,providerTurnId:null,startedAtMs:1,finishedAtMs:state.running?null:2,error:null,revision});
 },[projectScope,state.running]);
 const stateRef=useRef(state);stateRef.current=state;
 fixture.patch=patch=>setState(value=>({...value,...patch}));
 fixture.setStates=states=>setState(value=>({...value,states}));
 fixture.bind=()=>setState(value=>({...value,surface:{kind:"established",sessionId:"session-a"}}));
 const setChatSurface:ProjectEntryFixtureModel["setChatSurface"]=Object.assign((update:Parameters<ProjectEntryFixtureModel["setChatSurface"]>[0])=>setState(value=>({...value,surface:typeof update==="function"?update(value.surface):update})),{current:()=>stateRef.current.surface});
 const selectedId=state.surface.kind==="established"?state.surface.sessionId:null;
 const request=state.surface.kind==="draft"?state.surface.draft:null;fixture.draft=request;
 const definitions:AgentIntegrationDefinition[]=[agentDefinitionFixture({adapter:"opencode",name:"OpenCode",mode:"conversational"}),agentDefinitionFixture({adapter:"codex",name:"Codex",mode:"conversational"})];
 const catalog:AgentMetadataCache=useMemo(()=>({configurationRevision:"fixture",definitions,entries:Object.fromEntries(([ ["opencode","OpenCode"], ["codex","Codex"] ] as const).map(([id,name])=>[id,agentMetadataEntryFixture({adapter:id,probe:agentProbeFixture({id,name}),models:state.states[id]==="ready"?[option]:[]})])),initializationStates:state.states,permissionModes:{opencode:["requestApproval"],codex:["requestApproval"]},modelDiscovery:Object.fromEntries(definitions.map(d=>[d.adapter,{state:state.states[d.adapter]==="initializing"?"loading":state.states[d.adapter]==="failed"?"failed":"ready",detail:state.states[d.adapter]==="failed"?failure.data.technicalDetail:null}])),modelDiscoveryDiagnostics:{opencode:failure},conversationAvailable:Object.fromEntries(definitions.map(d=>[d.adapter,state.states[d.adapter]==="ready"])),connectionLayers:definitions.map(d=>agentConnectionLayersFixture({adapter:d.adapter,nextAction:"none",install:{state:"ready",detail:null,version:"1"}}))}),[state.states]);
 useEffect(()=>{applicationStore.setState({agentCatalog:catalog});},[catalog]);
 fixture.catalog=catalog;
 const ready=definitions.find(d=>state.states[d.adapter]==="ready")?.adapter;
 const display=ready??definitions.find(d=>state.states[d.adapter]!=="unconfigured")?.adapter;
 const base=intentFixture(null);
 const projection:IntentProjection={...base,configuration:{...base.configuration,defaultSelections:display?[target(display)]:[]},resolutions:{
  ...base.resolutions,
  discuss:{...base.resolutions.discuss,selection:ready?target(ready):null,displayTarget:display?target(display):null},
  draft:{...base.resolutions.draft,selection:ready?target(ready):null,displayTarget:display?target(display):null},
  execute:{...base.resolutions.execute,selection:ready?target(ready):null,displayTarget:display?target(display):null},
  review:{...base.resolutions.review,selection:ready?target(ready):null,displayTarget:display?target(display):null},
 },triggerIntents:{...base.triggerIntents,changeNewSession:"discuss",principlesNewSession:"discuss"}};
 const change=state.change;const behavior=state.behavior;
 const setWorkspaceView:ProjectEntryFixtureModel["setWorkspaceView"]=view=>setState(value=>({...value,view:typeof view==="function"?view(value.view):view}));
 const selectedRef=useRef<string|null>(selectedId);selectedRef.current=selectedId;
 const draftRef=useRef<string|null>(null);
 const runtime=useAgentSessionRuntime({projectScope,desktop:false,locale:"zh-CN",errorCopy:useRef("Error"),agentConfiguration:null,agentSessions:[session],evidenceReviewBySessionId:{},selectedChange:change,behaviorPanel:behavior,selectedChatSessionId:selectedId,selectedChatSessionIdRef:selectedRef,pendingSessionRequest:request,projectedActiveSessionIds:[],activeDraftSessionIdRef:draftRef,intentProjection:projection,agentMetadata:catalog,agentModels:Object.fromEntries(definitions.filter(d=>state.states[d.adapter]==="ready").map(d=>[d.adapter,[option]]))});
 fixture.runtimeSelection={effort:runtime.activeReasoningEffort,tier:runtime.activeServiceTier};
 return projectEntryModelFixture({...runtime,projectScope,chatRailDrag:useRef(null),newSessionPointer:useRef(null),newSessionDragTarget:useRef(null),suppressNewSessionClick:useRef(false),selectedProjectIdRef:useRef("project-a"),locale:"zh-CN",t:locales["zh-CN"],desktop:false,agentMetadata:catalog,agentModels:Object.fromEntries(definitions.filter(d=>state.states[d.adapter]==="ready").map(d=>[d.adapter,[option]])),intentState:{projection,error:null,readError:null,saveError:null,saving:false,save:async()=>null,refresh:async()=>{}},selectedProject:{id:"project-a",name:"Project A",sourcePath:"/fixture/project-a",sdablePath:"/fixture/project-a/.sdable",managementPath:"/fixture/project-a/.sdable",gitStatus:"existing",available:true},
 selectedChangeId:change?.id??null,selectedChange:change,selectedChatSessionId:selectedId,selectedChatSessionIdRef:selectedRef,activeDraftSessionIdRef:draftRef,chatSurface:state.surface,workspaceView:state.view,behaviorPanel:behavior,pendingSessionRequest:request,
 agentSessions:[session],changes:change?[change]:[],
 chatEvents:selectedId?[{eventId:"history",sequence:1,kind:"userMessage",content:"Saved conversation history",parts:[],source:"composer"}]:[],activeSessionSpace:behavior??"changes",changeRuntimeById:change?{[change.id]:changeRuntimeFixture({state:{stage:"running",activity:{kind:"executing"},attention:null,notices:["running"]},capabilities:{...changeRuntimeFixture({state:{stage:"done"}}).capabilities,stop:{status:"allowed"}}})}:{},
 setWorkspaceView,setSelectedChangeId:noop,setError:noop,setChatStartError:noop,setChatSurface,setSessionActivationError:noop,setChatRailChangeOrder:noop,setChatRailSessionOrder:noop,setNewSessionDragLine:noop,
 setCollapsedChatRailChanges:noop,setExpandedChatRailChanges:noop,
 refreshAgentCatalog,retryChatHistory:noop,settingsOpen,settingsSection:"agents",navigatePage:(route)=>{fixture.configured++;if(route.space==="settings")setSettingsOpen(true);},
 });
}
