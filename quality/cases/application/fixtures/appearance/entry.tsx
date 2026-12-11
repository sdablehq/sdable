import "@desktop/styles/appearance.scss";
import type {SessionEvent,SessionMessagePartStatus} from "@desktop/types/session";
import {agentModelFixture} from "../../../../fixtures/data/domain-data";
import {assistantThreadFixtureProps} from "../../../../fixtures/data/assistant-thread";

      import {useState} from "react";
      import {createRoot} from "react-dom/client";
      import {useTheme} from "@desktop/preferences/theme";
      import {AppearanceSettingsPanel} from "@desktop/features/settings/AppearanceSettingsPanel";
      import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
      import {SettingsGroup} from "@desktop/features/settings/SettingsGroup";
      import {Menu} from "@base-ui/react/menu";
      import "@desktop/features/settings/PreviewBundlesPanel.scss";
      import {AssistantActivity} from "@desktop/features/chat/AssistantActivity";
      import {locales} from "@desktop/i18n/locales";
      import {AssistantThread} from "@desktop/features/chat/AssistantThread";
      import "@desktop/styles/app.scss";
      function Harness() {
        const {theme,setTheme,appearanceSettings} = useTheme();
        const [activityStatus,setActivityStatus] = useState<SessionMessagePartStatus>("running");
        const [events,setEvents] = useState<SessionEvent[]>([]);
        const [checked,setChecked] = useState(false);
        const labels = assistantThreadFixtureProps();
        return <><nav id="navigation">Navigation</nav><article className="assistant-markdown" id="business-document">Business document</article>
          <section id="theme-probes"><SettingsGroup title="Theme surface checks" description="Readable supporting information">
            <Menu.Root modal={false}>
              <Menu.Trigger aria-label="Theme menu">Theme menu</Menu.Trigger>
              <Menu.Portal><Menu.Positioner className="settings-menu-positioner" side="bottom" align="end" sideOffset={5}>
                <Menu.Popup className="preview-bundle-menu" aria-label="Theme menu">
                  <Menu.CheckboxItem label="Codex" checked={checked} onCheckedChange={setChecked}>Codex</Menu.CheckboxItem>
                </Menu.Popup>
              </Menu.Positioner></Menu.Portal>
            </Menu.Root>
          </SettingsGroup></section>
          <AppearanceSettingsPanel theme={theme} setTheme={setTheme} settings={appearanceSettings} locale="en-US" />
          <button onClick={()=>setActivityStatus("complete")}>Complete activity</button>
          <button onClick={()=>setActivityStatus("incomplete")}>Fail activity</button>
          <button onClick={()=>setActivityStatus("running")}>Run activity</button>
          <section id="rhythm" className="assistant-thread"><div className="assistant-thread__viewport"><div className="assistant-message">
            <div className="assistant-markdown"><p>First main message</p></div>
            <AssistantActivity addResult={()=>{}} resume={()=>{}} respondToApproval={async()=>{}} status={{type:"running"}} type="tool-call" toolCallId="activity" toolName="activity" argsText="" args={{items:[{id:"activity",kind:"toolCall",status:activityStatus,toolName:"Guardian Review",arguments:JSON.stringify({command:"rg source"}),result:"Explicit approval required",text:"Reviewing the source"}]}} copy={locales["en-US"]} />
            <div className="assistant-markdown"><p>Second main message</p></div>
          </div></div></section>
          <section id="real-chat"><AssistantThread permissionModes={["requestApproval", "approveForMe", "fullAccess"]} {...labels} composerIdentity="appearance-test" composerKey="fixture-input"
            events={events} modelSelectionEnabled={true} models={[agentModelFixture({id:"test",name:"Test"})]} model="test" locale="en-US" agents={[]} agent="test" onAgentChange={()=>{}} permissionMode="approveForMe" onPermissionModeChange={()=>{}}
            onEdit={async ()=>{}} onSend={async text=>{setEvents([{eventId:"u",sequence:1,kind:"userMessage",content:text,parts:[]},{eventId:"a",sequence:2,kind:"assistantMessage",interrupted:true,providerTurnId:"appearance-turn",content:"Agent reply with \u0060inline\u0060 code.\n\n\u0060\u0060\u0060js\nconst answer = 42;\n\u0060\u0060\u0060",parts:[]}]);return {kind:"accepted"};}} /></section>
        </>;
      }
      createRoot(document.getElementById("root")!).render(<ErrorNotifications><Harness/></ErrorNotifications>);
