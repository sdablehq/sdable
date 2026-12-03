import { render } from "vitest-browser-react/pure";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs} from "@tauri-apps/api/core";
import type {AgentMetadataCache,AgentModelDiscovery} from "@desktop/types/session";
import {ipcArguments,stringArgument} from "../../../../fixtures/tauri/browser-ipc";
import {agentModelFixture,agentProbeFixture,agentMetadataEntryFixture,agentDefinitionFixture,agentConnectionLayersFixture,agentConfigurationFixture} from "../../../../fixtures/data/domain-data";
import {useState} from "react";
import {AgentModelSelection} from "@desktop/components/agent/AgentModelSelection";
import {AgentIntentsPanel} from "@desktop/features/settings/AgentIntentsPanel";
import {intentFixture} from "../../../../fixtures/data/intent";
import {AgentConnectionsPanel} from "@desktop/features/settings/AgentConnectionsPanel";
import {useProjectEntryAgentActions} from "@desktop/features/projects/useProjectEntryAgentActions";
import {locales} from "@desktop/i18n/locales";
declare const window: Omit<Window,"show"> & {calls:{command:string;args:InvokeArgs|undefined}[];show:(state:AgentModelDiscovery["state"])=>void;finish:()=>void;selectModel:(model:string)=>void};
export function mountFixture(container: HTMLElement) {

const t = locales["zh-CN"];
const models = [agentModelFixture({id:"gpt-6-astra",name:"GPT-6-Astra",isDefault:true,inputModalities:["text"],supportedReasoningEfforts:["medium","high"],defaultReasoningEffort:"medium",supportedServiceTiers:[]})];
const probe = agentProbeFixture({id:"codex",name:"Codex",state:"ready",chatCapable:true,executablePath:"/fixture/codex"});
const entry = agentMetadataEntryFixture({adapter:"codex",probe,runtimeFingerprint:{agent:"codex",runtime:"codex-app-server-acp"}});
let catalog:AgentMetadataCache = {configurationRevision:"fixture",entries:{codex:{...entry,models:[]}},definitions:[],modelDiscovery:{codex:{state:"loading",detail:null}}};
window.calls = [];
mockIPC(async(command,payload) => {const args=ipcArguments(payload);
      window.calls.push({command,args:payload});
      if(command === "get_agent_catalog") return catalog;
      if(command === "get_agent_authentication_inventory") return [];
      if(command === "get_agent_connector_status") return {adapter:stringArgument(args,"adapter"),state:"ready"};
      if(command === "refresh_agent_models") {
        window.show("loading");
        return new Promise<void>(resolve => { window.finish = () => {window.show("ready"); resolve();}; });
      }
      throw Error(command);
    }, { shouldMockEvents: true });
const noop = () => {};
const layers=[agentConnectionLayersFixture({adapter:"codex",node:{state:"ready",version:"v22.20.0",detail:null},availability:{repair:null,state:"available",detail:null,options:[{id:"codex-app",label:"App",available:true,version:"codex-cli 0.153.4",detail:null},{id:"system",label:"CLI",available:true,version:"codex-cli 0.148.0",detail:null}]},install:{state:"ready",detail:null,version:"1.12.0"},authentication:{state:"ready",detail:null,methods:[]},connection:{state:"connected",detail:null,version:null},capability:{state:"ready",detail:null,version:null},nextAction:"connect",maintenance:{action:null,detail:null}})];
function Harness() {
      const [value,setValue] = useState(catalog);
      const [runtime,setRuntime] = useState("codex-app");

      const selectRuntime = (id:string) => {window.calls.push({command:"select-runtime",args:{id}});setRuntime(id);};
      const [model,setModel] = useState("gpt-6-astra"); window.selectModel = setModel;
      window.show = (state) => {catalog={...catalog,entries:{codex:{...entry,models:state==="ready"?models:[]}},modelDiscovery:{codex:{state,detail:state==="failed"?"Provider offline":null,diagnostic:state==="failed"?{code:70043,message:"Model discovery failed",data:{context:{source:"model-catalog"},sources:[{code:"PROVIDER_IO",message:"Provider catalog unavailable"}]}}:null}}};catalog.modelDiscoveryDiagnostics = catalog.modelDiscovery?.codex?.diagnostic ? { codex: catalog.modelDiscovery.codex.diagnostic } : {};setValue(catalog);};
      const actions = useProjectEntryAgentActions({t,desktop:false,settingsOpen:false,setChatSurface:noop});
      const available = value.modelDiscovery?.codex?.state === "ready" ? models : undefined;
      const retry = () => actions.retryAgentModels("codex");
      return <main style={{maxWidth:980,margin:"36px auto",padding:24}}>
        <section aria-label="Composer" className="assistant-composer"><div className="assistant-composer__toolbar"><span>Codex</span>
          <AgentModelSelection variant="composer" models={available} model={model} reasoningEffort="medium" modelLabel={t.agentModel} reasoningEffortLabel={t.agentReasoningEffort} speedLabel={t.agentSpeed} standardSpeedLabel={t.agentStandardSpeed} fastSpeedLabel={t.agentFastSpeed} discovery={value.modelDiscovery?.codex} loadingLabel={t.agentCatalogLoading} failureLabel={t.agentCatalogFailed} retryLabel={t.retry} onRetry={retry} onChange={selection=>setModel(selection.model)} />
        </div></section>
        <AgentIntentsPanel state={{projection:intentFixture({agent:"codex",model:"gpt-6-astra",reasoningEffort:"medium",serviceTier:null,managedExecutionPermission:"requestApproval"}),error:null,saving:false,save:async()=>null,refresh:async()=>{}}} metadata={{...value,definitions:[agentDefinitionFixture({adapter:"codex",name:"Codex",mode:"conversational"})]}} locale="zh-CN" t={t} onRetryModels={retry}/>
        <AgentConnectionsPanel probes={[probe]} configuration={agentConfigurationFixture({runtimeSelections:{codex:runtime}})} error={null} definitions={[agentDefinitionFixture({adapter:"codex",name:"Codex",mode:"conversational",runtimeOptions:[{id:"codex-app",label:"App",runtimeContract:"acp"},{id:"system",label:"CLI",runtimeContract:"acp"}],authenticationOptions:[],connectionProtocol:{kind:"acp",delivery:"managed"}})]} onUseCodexApp={()=>selectRuntime("codex-app")} onUseSystem={()=>selectRuntime("system")} metadataEntries={value.entries} modelDiscovery={value.modelDiscovery} modelsByAdapter={available?{codex:available}:{}} connectionStatesByAdapter={{codex:"connected"}} connectionDetailsByAdapter={{}} connectionLayers={layers} onRetryModels={retry} onConnect={noop} onRunLogin={async()=>null} onOpenAuthConfiguration={noop} onSaveApiKey={async()=>false} onRemoveApiKey={async()=>false} onAuthenticationChange={noop} onPreferredAgentsChange={noop} t={t}/>
      </main>;
    }
document.documentElement.dataset.theme="light";
return render(<Harness/>, { container });
}
