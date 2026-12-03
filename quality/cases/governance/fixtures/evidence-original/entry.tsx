import { render } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc.ts";
import type { InvokeArgs } from "@tauri-apps/api/core";
import type { EvidenceRecord, EvidenceKind } from "@desktop/types/evidence";
import {useState} from "react";
import {EvidenceOriginalDialog} from "@desktop/features/projects/EvidenceOriginalDialog";
import {EvidenceContent} from "@desktop/features/evidence/EvidenceContent";
import {locales} from "@desktop/i18n/locales";
type Request = {resolve:(value:unknown)=>void;reject:(reason:unknown)=>void};
declare const window: Window & { calls:{command:string;args:InvokeArgs|undefined}[]; pending:Record<string,Request>; requests:Request[]; selectEvidence:(id:string,projectId?:string,changeId?:string,contentHash?:string,kind?:EvidenceKind)=>void; showContent:(kind:EvidenceKind,content:string)=>void };
export function mountFixture(container: HTMLElement) {


window.calls = [];
window.pending = {};
window.requests = [];
mockIPC((command,args) => {
      window.calls.push({command,args});
      return new Promise<unknown>((resolve,reject) => {const request={resolve,reject}; window.pending[stringArgument(ipcArguments(args),"evidenceId")] = request; window.requests.push(request);});
    }, { shouldMockEvents: true });
function Harness() {
      const [record,setRecord] = useState<EvidenceRecord|null>(null);
      const [content,setContent] = useState<{kind:EvidenceKind;content:string}|null>(null);
      window.selectEvidence = (id,projectId="project",changeId="change",contentHash="hash",kind="text") => setRecord({attemptId:"attempt",observerSession:null,source:"hostObservation",id,projectId,changeId,contentHash,kind,content:"resource reference",summary:id});
      window.showContent = (kind,value) => setContent({kind,content:value});
      return <>{record && <EvidenceOriginalDialog key={record.id} record={record} t={locales["en-US"]} onClose={() => setRecord(null)}/>}{content && <EvidenceContent kind={content.kind} content={content.content} locale="en-US"/>}</>;
    }
return render(<Harness/>, { container });
}
