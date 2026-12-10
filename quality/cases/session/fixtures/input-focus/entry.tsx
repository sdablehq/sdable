import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc.ts";
import {agentConfigurationFixture,agentDefinitionFixture,agentConnectionLayersFixture,agentModelFixture} from "../../../../fixtures/data/domain-data.ts";
import React, { useState } from "react";
import { AgentConnectionsPanel } from "@desktop/features/settings/AgentConnectionsPanel";
import { BehaviorWorkspace } from "@desktop/features/behavior/BehaviorWorkspace";
import { PlanConfirmationCard } from "@desktop/features/chat/PlanConfirmationCard";
import { AssistantThread } from "@desktop/features/chat/AssistantThread";
import { locales } from "@desktop/i18n/locales";
declare const window:Window & {rerender:()=>void};
export function mountFixture(container: HTMLElement) {

const t = locales["en-US"];
const noop = () => {};
mockIPC(async (command,payload) => {const args=ipcArguments(payload);
      if(command === "get_agent_authentication_inventory") return [{authenticationId:"key",state:"ready"}];
      if(command === "get_agent_connector_status") return {adapter:args.adapter,state:"ready"};
      return null;
    }, { shouldMockEvents: true });
function Harness() {
      const [mode,setMode] = useState(""); const [tick,setTick] = useState(0);
      const [principle,setPrinciple] = useState<string|null>(null); const [field,setField] = useState<"all"|"title"|"content"|null>(null);
      const [title,setTitle] = useState("Existing principle"); const [content,setContent] = useState("Body");
      const callbacks = {"onRefresh":noop,"onConnect":noop,"onRunLogin":async()=>null,"onOpenAuthConfiguration":noop,"onRemoveApiKey":async()=>true,"onAuthenticationChange":noop,"onUseSystem":noop,"onUseCodexApp":noop,"onPreferredAgentsChange":noop,"onProposeChange":noop,"onReclassifyPrinciple":async()=>{},"onRemovePrinciple":async()=>{},"onPrincipleScopeChange":noop,"onPrincipleApplicationChange":noop,"onDeletingPrincipleChange":noop};
      const labels={"emptyLabel":"emptyLabel","inputPlaceholder":"inputPlaceholder","sendLabel":"sendLabel","runningLabel":"runningLabel","thinkingLabel":"thinkingLabel","planLabel":"planLabel","toolRunningLabel":"toolRunningLabel","toolCompleteLabel":"toolCompleteLabel","toolStoppedLabel":"toolStoppedLabel","stopLabel":"stopLabel","editLabel":"editLabel","editCancelLabel":"editCancelLabel","agentLabel":"agentLabel","modelLabel":"modelLabel","reasoningEffortLabel":"reasoningEffortLabel","speedLabel":"speedLabel","standardSpeedLabel":"standardSpeedLabel","fastSpeedLabel":"fastSpeedLabel","permissionModeLabel":"permissionModeLabel","requestApprovalLabel":"requestApprovalLabel","approveForMeLabel":"approveForMeLabel","fullAccessLabel":"fullAccessLabel","attachmentLabel":"attachmentLabel","removeAttachmentLabel":"removeAttachmentLabel","copyLabel":"copyLabel","commandLabel":"commandLabel"};
      window.rerender = () => setTick(n=>n+1);
      return <><nav>{["api","principle","confirmation","message"].map(m=><button key={m} onClick={()=>setMode(m)}>{m}</button>)}<button id="other" onClick={()=>setTick(n=>n+1)}>Other {tick}</button></nav>
      {mode === "api" && <AgentConnectionsPanel {...callbacks} probes={[]} configuration={agentConfigurationFixture({authenticationSelections:{codex:"key"},runtimeSelections:{},preferredAgents:[]})} error={null} modelsByAdapter={{}} metadataEntries={{}} connectionLayers={[agentConnectionLayersFixture({adapter:"codex",node:{state:"ready",version:null,detail:null},availability:{state:"available",options:[],repair:null,detail:null},authentication:{state:"ready",detail:null,methods:[],options:[{authenticationId:"key",state:"ready",account:null,detail:null}]},connection:{state:"disconnected",detail:null,version:null},install:{state:"ready",detail:null,version:null},capability:{state:"ready",detail:null,version:null},nextAction:"connect",maintenance:{action:null,detail:null}})]} connectionStatesByAdapter={{}} connectionDetailsByAdapter={{}} definitions={[agentDefinitionFixture({adapter:"codex",name:"Codex",mode:"conversational",runtimeOptions:[],authenticationOptions:[{id:"key",label:"API credential",credentialKind:"apiKey",interaction:"secretEditor"}]})]} onSaveApiKey={async()=>true} t={t}/>}
      {mode === "principle" && <><button onClick={()=>{setPrinciple("new");setField("all");}}>Create principle</button><BehaviorWorkspace {...callbacks} panel="principles" specs={null} principles={[{key:"p",title:"Existing principle",content:"Body",scope:{kind:"project",projectId:"p"},application:"optional",revision:1}]} principleEditorKey={principle} principleEditField={field} principleTitleDraft={title} principleContentDraft={content} principleScopeDraft="project" principleApplicationDraft="optional" savingPrinciple={false} deletingPrincipleKey={null} onOpenPrinciple={key=>{setPrinciple(key);setField(null);}} onClosePrinciple={()=>{setPrinciple(null);setField(null);}} onEditPrincipleField={setField} onCancelPrincipleEdit={()=>{if(principle==="new")setPrinciple(null);setField(null);}} onSavePrinciple={async()=>{setPrinciple(null);setField(null);}} onPrincipleTitleChange={setTitle} onPrincipleContentChange={setContent} t={t}/></>}
      {mode === "confirmation" && <PlanConfirmationCard identity="fixture:input-focus:proposal" locale="en-US" onSubmit={async()=>{}}/>}
      {mode === "message" && <AssistantThread permissionModes={["requestApproval", "approveForMe", "fullAccess"]} {...labels} composerIdentity="s" events={[{eventId:"u",kind:"userMessage",content:"Original",sequence:1,parts:[]},{eventId:"a",kind:"assistantMessage",content:"Stopped",sequence:2,parts:[],interrupted:true,providerTurnId:"p"}]} locale="en-US" composerKey="fixture-input" agents={[]} agent="test" onAgentChange={noop} permissionMode="approveForMe" onPermissionModeChange={noop} models={[agentModelFixture({id:"test",name:"Test",inputModalities:["text"]})]} model="test" modelSelectionEnabled onEdit={async()=>{}}/>}
      </>;
    }
return render(<React.StrictMode><Harness/></React.StrictMode>, { container });
}
