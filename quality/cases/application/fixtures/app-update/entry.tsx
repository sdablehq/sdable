import { render } from "vitest-browser-react/pure";
import {mockIPC} from "@tauri-apps/api/mocks";
import type {InvokeArgs} from "@tauri-apps/api/core";
import type {AppResponse} from "@desktop/types/errors";
import {ipcArguments} from "../../../../fixtures/tauri/browser-ipc";
import {isRecord} from "../../../../contracts/value";
import {AppUpdatePanel} from "@desktop/features/settings/AppUpdatePanel";
import {ErrorNotifications} from "@desktop/components/ui/ErrorNotifications";
declare const window: Window & {calls:{command:string;args:InvokeArgs|undefined}[];currentUpdate:import("@desktop/state/application/applicationStore").UpdateStatus;nextCheck:import("@desktop/state/application/applicationStore").UpdateStatus["check"];finishCheck:()=>void};
export function mountFixture(container: HTMLElement, search: string) {

function updateCheck(phase:string,version:string|null,error:AppResponse|null=null){return {phase,version,error,notes: version ? "### English\n\n- Download now\n\n### 简体中文\n\n- 随时下载更新包" : null};}
function noConfirmation():typeof confirmation|null{return null;}
const mode = new URLSearchParams(search).get("mode") ?? "";
window.calls = [];
function initialUpdate(){return { phase: mode === "disabled" ? "disabled" : ["busy", "idle", "scope-change"].includes(mode) ? "ready" : mode === "failed" ? "failed" : mode === "downloading" ? "downloading" : mode === "uncertain" ? "installationUncertain" : "", version: "1.2.3", downloaded: 1234, total: 1234,
      error: mode === "failed" ? {code: 70042, message: "Update download failed", data: {errorId: "update-shared-occurrence-2026", context: {version: "1.2.3"}, sources: [{code: "NETWORK", message: "Update source was unreachable"}]}} : mode === "merged" ? {code: 70042, message: "Polled update failure", data: {errorId: "update-shared-occurrence-2026", sources: [{code: "STATUS_SOURCE", message: "Polled update source detail"}]}} : null,
      disabledReason: mode === "disabled" ? "Application updates are disabled by this build's configuration" : null, confirmation: noConfirmation(),
      check: updateCheck(["busy", "idle", "scope-change", "failed", "merged", "downloading"].includes(mode)?"available":"",["busy", "idle", "scope-change", "failed", "merged", "downloading"].includes(mode)?"1.2.3":null) };}
window.currentUpdate=initialUpdate();
window.nextCheck = mode === "current" ? updateCheck("current",null) : updateCheck("available","1.2.3");
const confirmation = { operationId: "download-1", revision: 1, scopeDigest: "actual-scope", projectCount: 1, agentTurnCount: 2, processCount: 0, previewCount: 0 };
mockIPC(async (command,payload)=>{const args=ipcArguments(payload);const submitted=isRecord(args.confirmation)?args.confirmation:null;
      window.calls.push({command,args:payload});
      if (command === "get_app_update") return structuredClone(window.currentUpdate);
      if (command === "check_app_update") {
        window.currentUpdate.check = {phase:"checking",version:null,error:null};
        if (mode === "checking") await new Promise<void>(resolve => { window.finishCheck = resolve; });
        window.currentUpdate.check = structuredClone(window.nextCheck);
        if (window.nextCheck.error) throw window.nextCheck.error;
        return structuredClone(window.currentUpdate);
      }
      if (command === "download_app_update") {
        if (mode === "merged") throw {code:70042,message:"Local update action failed",data:{errorId:"update-shared-occurrence-2026",sources:[{code:"ACTION_SOURCE",message:"Local update action detail"}]}};
        window.currentUpdate.phase = "ready"; return null;
      }
      if (command === "install_app_update") {
        if (mode === "idle" || mode === "scope-change" && submitted?.revision === 2) {
          window.currentUpdate.phase = "installing";
          window.currentUpdate.confirmation = null;
        } else {
          window.currentUpdate.phase = "awaitingConfirmation";
          window.currentUpdate.confirmation = mode === "scope-change" && submitted
            ? {...confirmation, revision:2, scopeDigest:"changed-scope",agentTurnCount:3} : confirmation;
        }
        return structuredClone(window.currentUpdate);
      }
      if (command === "plugin:dialog|message") return mode === "scope-change" ? "Yes" : "No";
      if (command === "cancel_app_update_confirmation") {
        if (submitted?.scopeDigest !== confirmation.scopeDigest) throw new Error("lost Host confirmation identity");
        window.currentUpdate = {...window.currentUpdate, phase:"ready", confirmation:null};
        return structuredClone(window.currentUpdate);
      }
      throw new Error("Unexpected command: " + command);
    }, { shouldMockEvents: true });
return render(<ErrorNotifications><AppUpdatePanel locale="zh-CN" /></ErrorNotifications>, { container });
}
