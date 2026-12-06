import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import {applicationStore} from "@desktop/state/application/applicationStore";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs} from "@tauri-apps/api/core";
import type {AgentConnectionLayers,AgentConnectorUpdateState} from "@desktop/types/session";
import {ipcArguments,stringArgument} from "../../../../fixtures/tauri/browser-ipc";
import {agentProbeFixture,agentDefinitionFixture,agentConfigurationFixture,agentConnectionLayersFixture,agentConnectorUpdateFixture} from "../../../../fixtures/data/domain-data";
declare const window: Window & {calls:{command:string;args:InvokeArgs|undefined}[];logins:string[];connects:string[];beginHostCheck:()=>void;finishHostCheck:()=>AgentConnectorUpdateState[];finishCheck:()=>void;finishInstall:(failed?:boolean)=>void;failCheck:boolean;noUpdate:boolean;changeCatalog:()=>void;reopen:()=>void;setDiagnostics:()=>void};

    import {createRoot} from "react-dom/client";
    import {flushSync} from "react-dom";
    import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
    import {AgentConnectionsPanel} from "@desktop/features/settings/AgentConnectionsPanel";
    import {locales} from "@desktop/i18n/locales";
    const params = new URLSearchParams(location.search);
    const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
    const t = locales[locale];
    const state = params.get("state") ?? "node";
    const node = state === "checking"
      ? {state:"checking",version:null,detail:null}
      : state === "node"
      ? {state:"missing",version:null,detail:"Node executable is not configured"}
      : {state:"ready",version:"v22.20.0",detail:null};
    const cli = {id:"codex-cli",label:"CLI",available:state !== "absent",version:state === "absent" ? null : "codex-cli 0.153.4",detail:state === "absent" ? "not found through the login shell" : null};
    const app = {id:"codex-app",label:"App",available:false,version:null,detail:"/Applications/Codex.app/Contents/Resources/codex was not found"};
    const options = [cli, app];
    const availability = state === "checking"
      ? {repair:null,state:"checking",detail:null,options:[]}
      : {repair:null,state: options.some(option => option.available) ? "available" : "missing", detail: cli.detail ?? app.detail, options};
    const installState = state === "partial" || state === "checking" || state === "guide-unconfigured" ? "missing" : state === "update" || state === "live-update" ? "updateAvailable" : "ready";
    const settled = state === "healthy" || state === "update" || state === "live-update";
    const live = state === "healthy" || state === "live-update";
    const layers:AgentConnectionLayers[] = [agentConnectionLayersFixture({adapter:"codex",node,availability,
      install:{state:installState,detail:installState === "missing" ? "The connection component is not downloaded yet" : installState === "updateAvailable" ? "installed 1.10.0, the catalog pins 1.12.0" : null,version:installState === "missing" ? null : installState === "updateAvailable" ? "1.10.0" : "1.12.0"},
      authentication:{state:settled ? "ready" : "missing",detail:null,methods:[]},
      connection:{state:live ? "connected" : "disconnected",detail:null,version:null},
      capability:{state:settled ? "ready" : "incomplete",detail:null,version:null},
      nextAction:state === "checking" ? "checking" : state === "node" ? "node" : state === "absent" ? "download" : state === "partial" || state === "guide-unconfigured" ? "install" : state === "update" ? "connect" : live ? "none" : "authenticate",
      maintenance:{action:installState === "updateAvailable" ? "update" : null,detail:null}})];
    if(state === "source-isolation") layers.push({...layers[0]!,adapter:"claude",availability:{repair:null,state:"available",detail:null,options:[{id:"claude-cli",label:"CLI",available:true,version:"claude-cli 0.153.4",detail:null}]},install:{state:"ready",version:"1.11.0",detail:null},nextAction:"authenticate",maintenance:{action:null,detail:null}});
    layers.push({...layers[0]!,adapter:"opencode",install:{state:"notRequired",version:null,detail:null},nextAction:"connect",maintenance:{action:null,detail:null}});
    const noop=()=>{};
    window.calls=[];
    window.connects=[];
    window.logins=[];
    const connectorCandidate={adapter:"codex",package:"@agentclientprotocol/codex-acp",version:"1.12.0",entry:"node_modules/@agentclientprotocol/codex-acp/dist/index.js",integrity:"sha512-integrity",releaseNotes:"verified release notes",upstreamVersion:null,verifiedAgainst:null};
    const snapshots=()=>layers.filter(layer=>["codex","claude"].includes(layer.adapter)).map(layer=>layer.connectorUpdate ?? agentConnectorUpdateFixture({adapter:layer.adapter,state:"unchecked"}));
    window.beginHostCheck=()=>{
      for(const layer of layers.filter(layer=>["codex","claude"].includes(layer.adapter))) layer.connectorUpdate=agentConnectorUpdateFixture({adapter:layer.adapter,state:"checking"});
      render();
    };
    window.finishHostCheck=()=>{
      for(const layer of layers.filter(layer=>["codex","claude"].includes(layer.adapter))) layer.connectorUpdate=agentConnectorUpdateFixture({adapter:layer.adapter,state:window.failCheck?"failed":"checked",checkedAt:100,candidate:window.failCheck||window.noUpdate?null:{definition:{...connectorCandidate,adapter:layer.adapter},directory:{package:"@agentclientprotocol/codex-acp",version:"1.12.0",integrity:"sha512-integrity",archiveUrl:"http://localhost/catalog.tgz",catalogSha256:"digest"},basis:{nodeDigest:"node-fixture",selectedClient:null},confirmationToken:"confirmed-"+layer.adapter},detail:window.failCheck?"fixture check failed":null});
      render(); if(window.failCheck) throw Error("fixture check failed"); return snapshots();
    };
    mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
      window.calls.push({command,args:payload});
      if(command==="get_agent_connector_updates") return snapshots();
      if(command==="check_agent_connector_updates") {
        window.beginHostCheck();
        if(params.get("deferCheck")==="true") await new Promise<void>(resolve=>{window.finishCheck=resolve;});
        return window.finishHostCheck();
      }
      if(command==="plugin:clipboard-manager|write_text") { (window as any).copiedError=args.text; return null; }
      if(command==="get_agent_authentication_inventory") return [];
      if(command==="get_agent_catalog") return {...applicationStore.getState().agentCatalog,connectionLayers:layers};
      if(command==="install_agent_connector") return new Promise((resolve,reject)=>{
        const layer=layers.find(layer=>layer.adapter===stringArgument(args,"adapter"));if(!layer)throw Error("Missing fixture Agent"); layer.connectorUpdate=agentConnectorUpdateFixture({adapter:layer.adapter,...layer.connectorUpdate,state:"installing"}); render();
        window.finishInstall=(failed)=>{
          if(failed) { layer.connectorUpdate=agentConnectorUpdateFixture({adapter:layer.adapter,...layer.connectorUpdate,state:"failed",candidate:null,detail:"fixture installation failed"}); render(); reject({code:70043,message:"fixture installation failed",data:{technicalDetail:"fixture installation failed",errorId:"install-codex",context:{adapter:args.adapter}}}); return; }
          layers[0]!.node={state:"checking",version:null,detail:null};
          layers[0]!.availability={repair:null,state:"checking",detail:null,options:[]};
          layers[0]!.install={state:"ready",version:"1.12.0",detail:null};
          layers[0]!.nextAction="checking";
          layer.connectorUpdate=agentConnectorUpdateFixture({adapter:stringArgument(args,"adapter"),state:"unchecked"});
          render();
          resolve(null);
        };
      });
      return null;
    });
    window.changeCatalog=()=>{layers[0]!.connectorUpdate=agentConnectorUpdateFixture({adapter:"codex",state:"unchecked",detail:"basis changed"});render();};
    window.reopen=()=>flushSync(()=>{generation++;render();});
    window.setDiagnostics=()=>{const diagnostic={code:70043,message:"Host install failed",data:{context:{source:"connector-install"},sources:[{code:"INSTALL_IO",message:"Registry package missing"}]}};layers[0]!.checks=[{id:"install",title:t.agentStepInstall,state:{status:"settled",conclusion:{kind:"failed",error:diagnostic}}}];layers[0]!.install.diagnostic=diagnostic;layers[0]!.availability.options[0]!.diagnostic=diagnostic;render();};
    let generation = 0;
    const root=createRoot(document.getElementById("root")!);
    const render=()=>root.render(<ErrorNotifications key={generation}><main className="settings-frame__pane"><AgentConnectionsPanel probes={[agentProbeFixture({id:"codex",name:"Codex",state:"ready",chatCapable:true,executablePath:"/fixture/codex"}),agentProbeFixture({id:"claude",name:"Claude Code",state:"ready",chatCapable:true,executablePath:"/fixture/claude"})]}
      configuration={agentConfigurationFixture()} error={null}
      definitions={state === "awaiting" ? [] : [agentDefinitionFixture({adapter:"codex",name:"Codex",mode:"conversational",runtimeOptions:[{id:"codex-cli",label:"CLI",runtimeContract:"acp"},{id:"codex-app",label:"App",runtimeContract:"acp"}],authenticationOptions:[{id:"account",label:"Account",credentialKind:"account",interaction:"login"}],connectionProtocol:{kind:"acp",delivery:"managed"}}),...(state === "source-isolation" ? [agentDefinitionFixture({adapter:"claude",name:"Claude Code",mode:"conversational",runtimeOptions:[{id:"claude-cli",label:"CLI",runtimeContract:"acp"}],authenticationOptions:[{id:"account",label:"Account",credentialKind:"account",interaction:"login"}],connectionProtocol:{kind:"acp",delivery:"managed"}})] : []),agentDefinitionFixture({adapter:"deepseek",name:"DeepSeek",mode:"configurationOnly",runtimeOptions:[],authenticationOptions:[]}),agentDefinitionFixture({adapter:"opencode",name:"OpenCode",mode:"conversational",runtimeOptions:[],authenticationOptions:[]}),agentDefinitionFixture({adapter:"pi",name:"Pi",mode:"configurationOnly",runtimeOptions:[],authenticationOptions:[]})]}
      metadataEntries={{}} modelsByAdapter={{}} connectionStatesByAdapter={{codex:state === "healthy" ? "connected" : "disconnected"}} connectionDetailsByAdapter={{}} {...(state === "awaiting" ? {} : {connectionLayers:layers})}
      onConnect={adapter=>window.connects.push(adapter)} onRunLogin={async(adapter)=>{window.logins.push(adapter);return null;}} onOpenAuthConfiguration={noop} onSaveApiKey={async()=>false} onRemoveApiKey={async()=>false} onAuthenticationChange={noop} onUseSystem={noop} onUseCodexApp={noop} onPreferredAgentsChange={noop} variant={params.get("guide") === "true" ? "guide" : "settings"} t={t}/>
    </main></ErrorNotifications>);
    render();
