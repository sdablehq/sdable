import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import {StrictMode, useRef, useState} from "react";
import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
import {ErrorProjection} from "@desktop/components/ui/ErrorProjection";
import {reportError as notifyError} from "@desktop/lib/errorReporting";
import {PlanConfirmationCard} from "@desktop/features/chat/PlanConfirmationCard";
import {UserInputPanel} from "@desktop/features/chat/UserInputPanel";
import {WorkspaceUsage} from "@desktop/features/projects/WorkspaceUsage";
import {MarkdownLink} from "@desktop/components/ui/MarkdownLink";
declare const window: Window & {calls:number;rejectActions:boolean;hold:boolean;notify:(id:string,detail?:string)=>void;breakNotifications:()=>void;plain:()=>void;failPending:()=>void;runIndependent:()=>Promise<void>;hideSource:()=>void;navigate:(next:string)=>void;retries:number};
export function mountFixture(container: HTMLElement, search: string) {

const params = new URLSearchParams(search);
const locale = params.get("locale") === "zh-CN" ? "zh-CN" : "en-US";
localStorage.setItem("sdable.locale", locale);
document.documentElement.dataset.theme = params.get("theme") ?? "light";
window.calls = 0;
window.rejectActions = true;
window.hold = false;
const failure = (id:string, detail="Original source detail") => ({code:40001,message:"Operation failed",data:{errorId:id,context:{detail},sources:[{code:"IO",message:"Original cause"}],handlingErrors:[{code:70002,message:"Cleanup failed",data:{token:"abc123456789"}}]}});
window.notify = (id, detail) => notifyError(failure(id, detail), {locale, title: locale === "en-US" ? "Save changes" : "保存修改"});
window.breakNotifications = () => notifyError("Notification outlet failure", {locale, title: {} as unknown as string});
window.plain = () => notifyError("A plain failure", {locale});
async function submit():Promise<void> {
      const id = "action-" + ++window.calls;
      if (window.hold) return new Promise<void>((_, reject) => { window.failPending = () => reject(failure(id)); });
      if (window.rejectActions) throw failure(id);
    }
window.runIndependent = async () => {
      try { await submit(); }
      catch (error) { notifyError(error, {locale, title: "Independent action " + window.calls}); }
    };
mockIPC(async command => {
      if (command === "inspect_attempt_workspace_usage") { await submit(); return {workspacePath:"/workspace",bytes:0,files:0}; }
      if (command === "open_external_url") return submit();
      throw Error(command);
    }, { shouldMockEvents: true });
function App() {
      const [visible, setVisible] = useState(true);
      const [history, setHistory] = useState(false);
      const [route, setRoute] = useState("work");
      const dialog = useRef<HTMLDialogElement>(null);
      window.hideSource = () => setVisible(false);
      window.navigate = next => { window.history.pushState({}, "", "#" + next); setRoute(next); };
      return <>
        <label>Independent input<input aria-label="Independent input" /></label>
        <span data-testid="route">{route}</span>
        <button onClick={() => dialog.current!.showModal()}>Open native modal</button>
        <button onClick={() => setHistory(!history)}>Toggle history</button>
        {history && <section data-testid="history"><ErrorProjection error={failure("historical")} locale={locale} /><button onClick={() => {window.retries=(window.retries??0)+1;}}>Retry blocked load</button></section>}
        <div data-testid="constrained" style={{height:260,overflow:"hidden",transform:"translateZ(0)",contain:"paint",marginTop:100}}>
          {visible && route === "work" && <PlanConfirmationCard identity="fixture:global-error-notifications:proposal" locale={locale} onSubmit={submit} />}
        </div>
        <section data-testid="answers"><UserInputPanel locale={locale} request={{requestId:"r",sessionId:"s",turnId:"t",questions:[{id:"q",header:"Choice",question:"Pick one",options:[{label:"One",description:"First"},{label:"Two",description:"Second"}]}]}} onRespond={submit} /></section>
        <section data-testid="workspace-usage"><WorkspaceUsage locale={locale} projectId="project" attemptId="attempt" workspacePath="/workspace" /></section>
        <section data-testid="link"><MarkdownLink href="https://example.com/docs">Open documentation</MarkdownLink></section>
        <dialog ref={dialog} style={{width:300,height:190,overflow:"hidden"}}>
          <button onClick={() => window.notify("modal")}>Fail in native modal</button>
          <button onClick={() => dialog.current!.close()}>Close native modal</button>
        </dialog>
      </>;
    }
return render(<StrictMode><ErrorNotifications><App /></ErrorNotifications></StrictMode>, { container });
}
