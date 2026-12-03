import { render } from "vitest-browser-react/pure";
import { vi } from "vitest";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs} from "@tauri-apps/api/core";
import {agentConnectionLayersFixture,agentDefinitionFixture,agentConfigurationFixture} from "../../../../fixtures/data/domain-data";
import {useState} from "react";
import {AgentConnectionsPanel} from "@desktop/features/settings/AgentConnectionsPanel";
import {AgentConnectionNotice} from "@desktop/features/chat/AgentConnectionNotice";
import {locales} from "@desktop/i18n/locales";
declare const window: Window & {calls:{command:string;args?:InvokeArgs|undefined}[];selections:string[];repaired:boolean;copied:string};
export async function mountFixture(container: HTMLElement, search: string) {

const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
const t = locales[locale];
localStorage.setItem("sdable.locale", locale);
window.calls = [];
window.selections = [];
window.repaired = false;
vi.spyOn(navigator.clipboard, "writeText").mockImplementation(async text => { window.copied = text; });
mockIPC(async (command, args) => {
  window.calls.push({ command, args });
  if (command === "get_agent_catalog") return { configurationRevision: "fixture", definitions: [], entries: {} };
  if (command === "check_agent_runtime") await rendered.rerender(<App repaired={window.repaired} />);
  return null;
}, { shouldMockEvents: true });
function App({ repaired }: { repaired: boolean }) {
      const [selected, setSelected] = useState("codex-app");
      const detail = "Codex App package entrypoint is unavailable\nFull package diagnostic";
      const ready = selected === "codex-cli" || repaired;
      const installState = params.get("install") ?? "ready";
      const layers = agentConnectionLayersFixture({adapter:"codex",configurationLocked:params.has("locked"),
        node:{state:"ready",version:"v22.20.0",detail:null},
        availability:{state:ready?"available":"unavailable",detail:ready?null:detail,
          repair:ready?null:"application",options:[
            {id:"codex-cli",label:"CLI",available:true,version:"codex-cli 0.158.0",detail:null},
            {id:"codex-app",label:"App",available:repaired,version:repaired?"codex-cli 0.158.0":null,detail:repaired?null:detail}]},
        install:{state:installState,detail:null,version:"1.12.0"},
        authentication:{state:"ready",detail:null,methods:[],options:[]},
        connection:{state:"disconnected",detail:null,version:null},capability:{state:"unknown",detail:null,version:null},
        nextAction:!ready?"runtime":installState==="missing"?"install":"connect",
        maintenance:{action:null,detail:null}});
      const onConnect=()=>window.calls.push({command:"connect"});
      const onRunLogin=async()=>{window.calls.push({command:"login"});return null;};
      const onUseSystem=()=>{window.selections.push("codex-cli");setSelected("codex-cli");};
      const noop=()=>{};
      if(params.has("notice")) return <AgentConnectionNotice adapter="codex" agentName="Codex" layers={layers} t={t} onConnect={onConnect} onRunLogin={onRunLogin}/>;
      return <AgentConnectionsPanel probes={[]}
        configuration={agentConfigurationFixture({runtimeSelections:{codex:selected}})} error={null}
        definitions={[agentDefinitionFixture({adapter:"codex",name:"Codex",mode:"conversational",runtimeOptions:[{id:"codex-cli",label:"CLI",runtimeContract:"acp"},{id:"codex-app",label:"App",runtimeContract:"acp"}],authenticationOptions:[],connectionProtocol:{kind:"acp",delivery:"managed"}})]}
        metadataEntries={{}} modelsByAdapter={{}} connectionStatesByAdapter={{codex:"disconnected"}} connectionDetailsByAdapter={{}} connectionLayers={[layers]}
        onConnect={onConnect} onRunLogin={onRunLogin} onOpenAuthConfiguration={noop} onSaveApiKey={async()=>false} onRemoveApiKey={async()=>false} onAuthenticationChange={noop} onUseSystem={onUseSystem} onUseCodexApp={noop} onPreferredAgentsChange={noop} t={t}/>;
    }
const rendered = await render(<App repaired={false}/>, { container });
return rendered;
}
