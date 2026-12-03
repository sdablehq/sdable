import { render } from "vitest-browser-react/pure";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { InvokeArgs } from "@tauri-apps/api/core";
import {DefinitionReview} from "@desktop/features/chat/DefinitionReview";
import {MarkdownView} from "@desktop/components/ui/MarkdownView";
import "@desktop/styles/app.scss";
declare const window: Window & { calls: {command: string; args: InvokeArgs | undefined}[]; fail: boolean };
export function mountFixture(container: HTMLElement) {


window.calls=[];
window.fail=true;
mockIPC(async(command,args)=>{
      if(command !== "open_external_url") return null;
      window.calls.push({command,args}); if(window.fail)throw Error("Browser launch failed");
      return null;
    }, { shouldMockEvents: true });
function App(){
      return <main style={{maxWidth:680,margin:"20px auto",padding:16}}>
        <DefinitionReview review={{ version: 1, locale: "en-US", description: "Read the plan", documents: { proposal: "Late proposal", tasks: "Task arrived first", specs: [], design: "Design" } }} locale="en-US"/>
        <MarkdownView className="assistant-markdown" content={'[Apple · AirPods](https://www.apple.com/airpods/) and https://example.com/path\n\n[local](/page) [script](javascript:alert) [credentials](https://user:pass@example.com)'}/>
      </main>;
    }
return render(<ErrorNotifications><App/></ErrorNotifications>, { container });
}
