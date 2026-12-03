import "@desktop/styles/appearance.scss";
import "@desktop/styles/app.scss";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs, InvokeOptions} from "@tauri-apps/api/core";
import {emit} from "@tauri-apps/api/event";
import type {ActionExecution} from "@desktop/types/action";
import type {AppResponse} from "@desktop/types/errors";
import {ipcArguments} from "../../../../fixtures/tauri/browser-ipc";
import {actionExecutionFixture} from "../../../../fixtures/data/domain-data";
declare const window: Window & {calls:{command:string;args:InvokeArgs|undefined}[];results:Record<string,unknown>;failures:Record<string,unknown>;agentExecution:ActionExecution;failure:(id:string,detail?:string)=>AppResponse;emit:(event:string,payload:unknown)=>void;rejectSubscription:boolean;releaseStartupDiagnosticRead?:()=>void;command:(command:string,args?:InvokeArgs)=>Promise<unknown>;caught:unknown;subscribe:()=>Promise<unknown>;subscriptionError:unknown;unhandled:()=>void;mount:()=>void;__TAURI_INTERNALS__:{invoke:(command:string,args?:InvokeArgs,options?:InvokeOptions)=>Promise<unknown>}};

    import {StrictMode, useState} from "react";
    import {createRoot} from "react-dom/client";
    import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
    import {WorkspaceErrorBoundary} from "@desktop/components/ui/WorkspaceErrorBoundary";
    import {HostDiagnosticLog} from "@desktop/features/actions/HostDiagnosticLog";
    import {ElicitationPanel} from "@desktop/features/chat/ElicitationPanel";
    import {invoke} from "@desktop/lib/desktop";
    import {listen} from "@desktop/lib/events";
    import {installApplicationErrorReporting} from "@desktop/lib/applicationErrorReporting";
    const params = new URLSearchParams(location.search);
    localStorage.setItem("sdable.locale", "en-US");
    window.calls = []; window.results = {}; window.failures = {};
    const failure = (id:string, detail = "Original owner diagnostic") => ({code:40501, message:"Operation failed", data:{errorId:id, technicalDetail:detail}});
    window.failure = failure;
    window.agentExecution = actionExecutionFixture({
      id: "agent", projectId: "p", changeId: "c", domain: "session", kind: "agentTurn", actor: {kind: "human"},
      title: "Agent turn", status: "failed", revision: 1, startedAtMs: Date.now(), updatedAtMs: Date.now(),
      deadlineAtMs: Date.now() + 60000, presentation: "inline", recoverable: true,
      steps: [{key: "preflight", status: "failed"}], outputs: [], resultSummary: failure("failure:agent"),
      resultReason: "Original owner diagnostic",
    });
    window.emit = emit;
    mockIPC(async (command, payload) => {
        window.calls.push({command,args:payload});
        if (window.failures[command]) throw window.failures[command];
        if (command === "get_startup_diagnostics") {
          const snapshot = structuredClone(window.results[command] ?? []);
          if (params.has("hold-startup-diagnostic-read") && !window.releaseStartupDiagnosticRead) {
            await new Promise<void>(resolve => { window.releaseStartupDiagnosticRead = resolve; });
          }
          return snapshot;
        }
        if (Object.hasOwn(window.results,command)) return structuredClone(window.results[command]);
        if (command === "list_action_executions") return [];
        if (command === "get_app_update") return { phase: "idle", error: null };
        if (command==="respond_agent_interaction") return null;
        throw failure("command:"+command);
    }, { shouldMockEvents: true });
    const mockInvoke = window.__TAURI_INTERNALS__.invoke;
    window.__TAURI_INTERNALS__.invoke = (command, args, options) => {
      if (command === "plugin:event|listen" && window.rejectSubscription && ipcArguments(args).event === "fixture-subscription") {
        return Promise.reject(failure("subscription"));
      }
      return mockInvoke(command, args, options);
    };
    installApplicationErrorReporting();
    window.command = async(command,args) => { try { return await invoke(command,args); } catch(error) { window.caught=error;return undefined; } };
    window.subscribe = () => listen("fixture-subscription",()=>{}).catch(error=>{window.subscriptionError=error;});
    window.unhandled = () => { const error=new Error("Uncaught browser operation"); Promise.reject(error); };
    const renderFailure = new Error("Broken render");
    function Broken():never{throw renderFailure;}
    function App(){
      const [broken, setBroken] = useState(false);
      return <>
        <label>Draft<input aria-label="Draft" defaultValue="Keep the draft"/></label>
        {params.has("diagnostics") && <HostDiagnosticLog locale="en-US"/>}
        <button onClick={()=>setBroken(true)}>Break rendering</button>
        <WorkspaceErrorBoundary title="Workspace failed" description="Recover this workspace" retryLabel="Retry render">{broken?<Broken/>:<span>Workspace ready</span>}</WorkspaceErrorBoundary>
        <section data-testid="form"><ElicitationPanel locale="en-US" payload={{kind:"form",arguments:{message:"Enter a title",requestedSchema:{type:"object",properties:{title:{type:"string",title:"Title",minLength:2}},required:["title"]}}}} onRespond={async response=>{await invoke("respond_agent_interaction",{response});}} onOpenUrl={async()=>{}}/></section>
      </>;
    }
    const root=createRoot(document.getElementById("root")!);
    window.mount=()=>root.render(<StrictMode><ErrorNotifications><App/></ErrorNotifications></StrictMode>);
    if(!params.has("late-outlet"))window.mount();
