import "@desktop/styles/appearance.scss";
import type { ToolCallMessagePartProps } from "@assistant-ui/react";
const emptyArgs: ToolCallMessagePartProps["args"] = null;
const scalarArgs: ToolCallMessagePartProps["args"] = "input";
declare const window: Window & { archived:string[] };
import {useState} from "react";
      import {createRoot} from "react-dom/client";
      import {ChatWorkspace} from "@desktop/features/chat/ChatWorkspace";
      import {AssistantActivity} from "@desktop/features/chat/AssistantActivity";
      import {AssistantTool} from "@desktop/features/chat/AssistantTool";
      import {TurnTimeBlock} from "@desktop/features/chat/AssistantTurnTime";
      import {SpecList} from "@desktop/features/behavior/SpecList";
      import {ErrorProjection} from "@desktop/components/ui/ErrorProjection";
      import {enUS} from "@desktop/i18n/locales/en-US";
      import "@desktop/styles/app.scss";
      function Harness() {
        const [busy,setBusy] = useState(false);
        const [expanded,setExpanded] = useState(false);
        const [archived,setArchived] = useState<string[]>([]);
        window.archived = archived;
        return <>
          <button onClick={()=>setBusy(value=>!value)}>Toggle busy</button>
          {([{scope:"global",embedded:false},{scope:"change",embedded:true}] satisfies {scope:"global"|"change";embedded:boolean}[]).map(({scope,embedded})=><div key={scope} style={{height:360}}><ChatWorkspace sessionViews={[]} scope={scope} embedded={embedded}
            title={scope} chatLabel={scope} changeContext="context" backNavigation={<button>Back</button>} viewTabs={null}
            lifecycle="established" archiveDisabled={busy} archiveLabel="Archive" onArchive={()=>setArchived(value=>[...value,scope])}>
            <div className="chat-workspace__feedback" />
            <div className="assistant-thread"><div className="assistant-thread__viewport">Conversation</div><div className="assistant-thread__input-area">Composer</div></div>
          </ChatWorkspace></div>)}
          <div className="assistant-thread" id="activities">
            <AssistantActivity addResult={()=>{}} resume={()=>{}} respondToApproval={async()=>{}} type="tool-call" toolCallId="fixture" toolName="activity" argsText="" status={{type:"complete"}} args={{items:[{id:"empty",kind:"toolCall",status:"complete",current:false,activityKind:null,toolName:"Terminal",text:null,arguments:null,result:null}]}} copy={enUS} />
            <AssistantActivity addResult={()=>{}} resume={()=>{}} respondToApproval={async()=>{}} type="tool-call" toolCallId="fixture" toolName="activity" argsText="" status={{type:"complete"}} args={{items:[{id:"detail",kind:"toolCall",status:"complete",current:false,activityKind:null,toolName:"Terminal",text:null,arguments:"read source",result:"done"}]}} copy={enUS} />
            <AssistantActivity addResult={()=>{}} resume={()=>{}} respondToApproval={async()=>{}} type="tool-call" toolCallId="fixture" toolName="activity" argsText="" status={{type:"complete"}} args={{items:[
              {id:"read",kind:"toolCall",status:"complete",current:false,activityKind:null,toolName:"Terminal",text:null,arguments:null,result:null},
              {id:"web",kind:"toolCall",status:"complete",current:false,activityKind:null,toolName:"Web search",text:null,arguments:null,result:null},
              {id:"edit",kind:"toolCall",status:"complete",current:false,activityKind:null,toolName:"File changes",text:null,arguments:null,result:null},
            ]}} copy={enUS} />
            <AssistantTool addResult={()=>{}} resume={()=>{}} respondToApproval={async()=>{}} type="tool-call" toolCallId="empty" argsText="" toolName="Empty tool" args={emptyArgs} result={null} status={{type:"complete"}} runningLabel="Running" completeLabel="Complete" locale="en-US" copy={enUS} />
            <AssistantTool addResult={()=>{}} resume={()=>{}} respondToApproval={async()=>{}} type="tool-call" toolCallId="detail" argsText="input" toolName="Detailed tool" args={scalarArgs} result="output" status={{type:"complete"}} runningLabel="Running" completeLabel="Complete" locale="en-US" copy={enUS} />
            <TurnTimeBlock startedAtMs={null} live={false} settledSeconds={5} unknown={false} statusLabel={null}
              runningLabel={duration => duration} settledLabel={duration => duration ?? "Unknown duration"} processLabel="Elapsed time"
              processControl={{ expanded, controls: "fixture-process", toggle: () => setExpanded(value => !value) }} />
            <p id="fixture-process" hidden={!expanded}>Process content</p>
          </div>
          <section id="persistent-disclosures" style={{maxWidth:600}}>
            <SpecList specs={[{key:"reading",title:"Reading Specification",path:"openspec/specs/reading/spec.md"}]}
              documents={{"reading":{value:{key:"reading",title:"Reading Specification",path:"openspec/specs/reading/spec.md",fingerprint:"fixture",requirements:[{title:"Readable content",content:"Requirement content",scenarios:[{title:"Open details",content:"**WHEN** content is opened"}]}]},loading:false,error:null}}}
              onReadDocument={()=>{}} onRetryDocument={()=>{}} t={enUS} onProposeChange={()=>{}} />
            <ErrorProjection error={new Error("Storage request failed")} locale="en-US" />
          </section>
        </>;
      }
      createRoot(document.getElementById("root")!).render(<Harness/>);
