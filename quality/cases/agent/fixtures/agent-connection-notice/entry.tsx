import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs} from "@tauri-apps/api/core";
import type {AgentConnectionLayers,AgentConnectorUpdateState} from "@desktop/types/session";
import {ipcArguments,stringArgument} from "../../../../fixtures/tauri/browser-ipc";
import {agentConnectionLayersFixture,agentConnectorUpdateFixture} from "../../../../fixtures/data/domain-data";
import {useReducer} from "react";
import {AgentConnectionNotice} from "@desktop/features/chat/AgentConnectionNotice";
import {locales} from "@desktop/i18n/locales";
declare const window: Window & {calls:{command:string;args:InvokeArgs|undefined}[];logins:string[];connects:string[];beginHostCheck:()=>void;finishHostCheck:()=>AgentConnectorUpdateState[];finishCheck:()=>void;finishInstall:()=>void};
export function createFixture(search: string) {
let render: () => void;

const update=(patch:Partial<AgentConnectorUpdateState>):AgentConnectorUpdateState=>agentConnectorUpdateFixture({adapter:"codex",state:"unchecked",...patch});
const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
const t = locales[locale];
localStorage.setItem("sdable.locale",locale);
const action = params.get("action");
const nextAction:AgentConnectionLayers["nextAction"] = action === "install" || action === "authenticate" || action === "none" ? action : "connect";
const installState = params.get("install") ?? "ready";
const maintenance = params.get("maintenance") ?? "none";
const expectedConnectorCandidate = {entry:"node_modules/@agentclientprotocol/codex-acp/dist/index.js",adapter:"codex",package:"@agentclientprotocol/codex-acp",version:"1.12.0",integrity:"sha512-integrity",upstreamVersion:null,verifiedAgainst:null,releaseNotes:"verified release notes"};
const layers=agentConnectionLayersFixture({adapter:"codex",node:{state:"ready",version:"v22.20.0",detail:null},availability:{repair:null,state:"available",detail:null,options:[{id:"system",label:"CLI",available:true,version:"codex-cli 0.153.4",detail:null}]},install:{state:installState,detail:installState==="ready"?"version 1.12.0":null,version:installState==="ready"?"1.12.0":null},authentication:{state:"ready",detail:null,methods:[]},connection:{state:"disconnected",detail:null,version:null},capability:{state:"ready",detail:null,version:null},nextAction,maintenance:{action:maintenance==="update"?"update":maintenance==="refreshUpdate"?"refreshUpdate":null,detail:null}});
window.calls=[];
window.logins=[];
window.connects=[];
window.beginHostCheck=()=>{layers.connectorUpdate=update({state:"checking"});render();};
window.finishHostCheck=()=>{layers.connectorUpdate=update({state:"checked",checkedAt:100,candidate:{definition:expectedConnectorCandidate,directory:{package:"@agentclientprotocol/codex-acp",version:"1.12.0",integrity:"sha512-integrity",archiveUrl:"http://localhost/catalog.tgz",catalogSha256:"digest"},basis:{nodeDigest:"node-fixture",selectedClient:null},confirmationToken:"confirmed-codex"},detail:null});render();return [layers.connectorUpdate];};
mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
      window.calls.push({command,args:payload});
      if(command==="get_agent_connector_updates") return [layers.connectorUpdate ?? {adapter:"codex",state:"unchecked",candidate:null}];
      if(command==="check_agent_connector_updates") {
        window.beginHostCheck();
        if(params.get("deferCheck")==="true") await new Promise<void>(resolve=>{window.finishCheck=resolve;});
        return window.finishHostCheck();
      }
      if(command==="install_agent_connector") return new Promise(resolve=>{
        layers.connectorUpdate=update({...layers.connectorUpdate,state:"installing"});render();
        window.finishInstall=()=>{window.finishHostCheck();resolve(null);};
      });
      return {adapter:stringArgument(args,"adapter"),state:"ready",version:"1.12.0",detail:null};
    }, { shouldMockEvents: true });
function App() {
const [, refresh] = useReducer((value: number) => value + 1, 0);
render = refresh;
return (<div style={{padding:"20px",maxWidth:"760px"}}>
      <AgentConnectionNotice adapter="codex" agentName="Codex" layers={layers} t={t}
        onConnect={(adapter)=>{window.connects.push(adapter);}}
        onRunLogin={async(adapter)=>{window.logins.push(adapter);return null;}}/>
      <div style={{height:"40px"}}/>
      <AgentConnectionNotice adapter="codex" agentName="Codex" layers={{...layers,nextAction:"none"}} t={t} onConnect={()=>{}} onRunLogin={async()=>null}/>
    </div>);
}
return <App />;
}
