import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs} from "@tauri-apps/api/core";
import type {AgentMetadataCache,AgentPermissionMode} from "@desktop/types/session";
import type {IntentProjection,IntentSelectionInput,IntentConfigurationInput,AgentIntent} from "@desktop/types/agentIntent";
import {isRecord} from "../../../../contracts/value";
import {ipcArguments,stringArgument} from "../../../../fixtures/tauri/browser-ipc";
import {intentFixture} from "../../../../fixtures/data/intent";
import {agentModelFixture,agentDefinitionFixture,agentMetadataEntryFixture,agentProbeFixture,agentConnectionLayersFixture} from "../../../../fixtures/data/domain-data";
declare const window: Window & {calls:{command:string;args:InvokeArgs|undefined}[];failSave:boolean;deferNextRead:boolean;finishRead:(fail?:boolean)=>void;refresh:()=>Promise<void>;actionCount:number;clearPermissionModes:()=>void};
function nullableString(value:unknown):string|null {if(value===null||typeof value==="string")return value;throw Error("Invalid intent selection value");}
function nullablePermission(value:unknown):AgentPermissionMode|null {if(value===null)return null;if(value==="requestApproval"||value==="approveForMe"||value==="fullAccess")return value;throw Error("Invalid managed execution permission");}
function selection(value:unknown):IntentSelectionInput {if(!isRecord(value))throw Error("Invalid intent selection");return {agent:stringArgument(value,"agent"),model:stringArgument(value,"model"),reasoningEffort:nullableString(value.reasoningEffort),serviceTier:nullableString(value.serviceTier),managedExecutionPermission:nullablePermission(value.managedExecutionPermission)};}
function configurationInput(value:unknown):IntentConfigurationInput {
 if(!isRecord(value)||!Array.isArray(value.defaultSelections)||!isRecord(value.intents))throw Error("Invalid intent configuration");
 const preference=value.subagentModelPreference;
 if(preference!=="cost"&&preference!=="balanced"&&preference!=="capability")throw Error("Invalid subagent preference");
 const defaults=value.defaultSelections.map(selection);
 if(defaults.some(item=>item.managedExecutionPermission===null))throw Error("Every default choice needs a managed execution permission");
 const intents:IntentConfigurationInput["intents"]={};const names:AgentIntent[]=["discuss","draft","execute","review","observe"];
 for(const intent of names){const setting=value.intents[intent];if(setting===undefined)continue;if(!isRecord(setting))throw Error("Invalid intent settings");const chosen=setting.selection===null?null:selection(setting.selection);if(chosen&&intent!=="execute"&&chosen.managedExecutionPermission!==null)throw Error("Non-executable choices must not declare a permission");if(chosen&&intent==="execute"&&chosen.managedExecutionPermission===null)throw Error("Execute choice needs a managed execution permission");intents[intent]={...(intent==="observe"&&isRecord(setting.observation)?{observation:{independent:setting.observation.independent===true,assist:setting.observation.assist!==false}}:{}),selection:chosen,prompt:nullableString(setting.prompt),preferSubagents:setting.preferSubagents===true,reuseWorker:intent==="execute"&&setting.reuseWorker!==false};}
 return {defaultSelections:defaults,intents,subagentModelPreference:preference};
}
 import {createRoot} from "react-dom/client";
    import {AgentIntentsPanel} from "@desktop/features/settings/AgentIntentsPanel";
    import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
    import {AgentIntentPreview,AgentIntentPreviewContext} from "@desktop/components/agent/AgentIntentPreview";
    import {useAgentIntents} from "@desktop/features/settings/useAgentIntents";
    import {locales} from "@desktop/i18n/locales";
    const model=agentModelFixture({id:"model",name:"Model",isDefault:true,supportedReasoningEfforts:["low","high"],supportedServiceTiers:["fast"],defaultReasoningEffort:"low",defaultServiceTier:"fast"});
    const agent=new URLSearchParams(location.search).get("agent")??undefined;
    const cursor=agent==="cursor";
    const cursorModels=[agentModelFixture({id:"grok-4.7",name:"Grok 4.7",supportedReasoningEfforts:["low","medium","high","xhigh"],defaultReasoningEffort:"high",supportedServiceTiers:["fast"],defaultServiceTier:"fast"}),agentModelFixture({id:"deepseek-v41-flash-1017",name:"DeepSeek V4.1 Flash 1017",supportedReasoningEfforts:["none","low","medium","high","max"],defaultReasoningEffort:"high",supportedServiceTiers:[]}),agentModelFixture({id:"composer-2.5",name:"Composer 2.5",supportedServiceTiers:["fast"],defaultServiceTier:"fast"})];
    const choice=(agent:string)=>({agent,model:"model",reasoningEffort:"high",serviceTier:null,managedExecutionPermission:"requestApproval" as const,runtimeFingerprint:{agent,runtime:"acp"}});
    const cursorChoice={agent:"cursor",model:"grok-4.7",reasoningEffort:"high",serviceTier:"fast",managedExecutionPermission:"requestApproval" as const,runtimeFingerprint:{agent:"cursor",runtime:"acp"}};
    const metadata:AgentMetadataCache={configurationRevision:"fixture",entries:{codex:agentMetadataEntryFixture({adapter:"codex",probe:agentProbeFixture({id:"codex"}),models:[model]}),claude:agentMetadataEntryFixture({adapter:"claude",probe:agentProbeFixture({id:"claude"}),models:[model]}),cursor:agentMetadataEntryFixture({adapter:"cursor",probe:agentProbeFixture({id:"cursor"}),models:cursorModels})},definitions:[agentDefinitionFixture({adapter:"codex",name:"First Agent",mode:"conversational"}),agentDefinitionFixture({adapter:"claude",name:"Second Agent",mode:"conversational"}),agentDefinitionFixture({adapter:"cursor",name:"Cursor",mode:"conversational"}),agentDefinitionFixture({adapter:"deepseek",name:"Unsupported",mode:"configurationOnly"})],modelDiscovery:{codex:{state:"ready",detail:null},claude:{state:"ready",detail:null},cursor:{state:"ready",detail:null}},connectionLayers:[agentConnectionLayersFixture({adapter:"claude",nextAction:"none"})]};
    const token=(n:number)=>n.toString(16).padStart(48,"0");
    const base=intentFixture(cursor?cursorChoice:choice("claude"));
    let projection:IntentProjection={...base,configuration:{...base.configuration,revision:token(1),defaultSelections:cursor?[cursorChoice]:[choice("codex"),choice("claude")]},defaultStatuses:cursor?[{state:"qualified"}]:[{state:"unavailable",reason:"Configuration no longer qualifies"},{state:"qualified"}],permissionModes:{...base.permissionModes,cursor:["requestApproval"]}};
    window.calls=[];window.failSave=false;window.clearPermissionModes=()=>{projection={...projection,permissionModes:{}};};
    mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
      window.calls.push({command,args:payload});
      if(command==="get_agent_intents"){const snapshot=structuredClone(projection);if(window.deferNextRead){window.deferNextRead=false;return new Promise((resolve,reject)=>{window.finishRead=fail=>fail?reject(Error("late read failure")):resolve(snapshot);});}return snapshot;}
      if(command==="save_agent_intents"){
        if(window.failSave)throw Error("save failed fixture");
        if(args.expectedRevision!==projection.configuration.revision)throw Error("revision conflict");
        const input=configurationInput(args.configuration);
        projection={...projection,configuration:{...input,defaultSelections:input.defaultSelections.map(item=>({...item,runtimeFingerprint:{agent:item.agent,runtime:"acp"}})),intents:Object.fromEntries(Object.entries(input.intents).map(([intent,setting])=>[intent,{...setting,selection:setting.selection?{...setting.selection,runtimeFingerprint:{agent:setting.selection.agent,runtime:"acp"}}:null}])),contentRevision:projection.configuration.contentRevision+1,revision:token(parseInt(projection.configuration.revision ?? token(0),16)+1)}};
        return structuredClone(projection);
      }
      throw Error("Unexpected IPC: "+command);
    });
    function App(){const state=useAgentIntents(true,metadata,"Unknown error");window.refresh=state.refresh;return <main style={{maxWidth:860,margin:"32px auto",padding:20}}><AgentIntentsPanel state={state} metadata={metadata} locale="en-US" t={locales["en-US"]} onRetryModels={()=>{}}/><AgentIntentPreviewContext.Provider value={{projection:state.projection,locale:"en-US",metadata}}><AgentIntentPreview trigger="run"><button onClick={()=>{window.actionCount=(window.actionCount||0)+1;}}>Run fixture</button></AgentIntentPreview></AgentIntentPreviewContext.Provider></main>}
    createRoot(document.getElementById("root")!).render(<ErrorNotifications><App/></ErrorNotifications>);
