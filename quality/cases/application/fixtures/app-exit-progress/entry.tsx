import "@desktop/styles/app.scss";
import type {PreparationSnapshot} from "@desktop/types/storage";
import {mockIPC,mockWindows} from "@tauri-apps/api/mocks";
import {emit} from "@tauri-apps/api/event";
import {ipcArguments,stringArgument,booleanArgument} from "../../../../fixtures/tauri/browser-ipc";
import type {AppExitRequest} from "@desktop/types/appExit";
declare const window: Window & {request:AppExitRequest|null;lookupCount:number;emitExit:(phase:AppExitRequest["phase"],failures?:string[],requestId?:string)=>void;resolveCalls:{requestId:string;confirmed:boolean}[];delayCancel:boolean;finishCancel:(fail?:boolean)=>void;rejectCancel:boolean;rejectConfirm:boolean;forceQuitCalls:number;forceQuitRequestIds:string[]};

      import { createRoot } from "react-dom/client";
      import App from "@desktop/App";
      const params = new URLSearchParams(location.search);
      if (params.has("english")) localStorage.setItem("sdable.locale", "en-US");
      const phase = params.get("phase") || "stoppingWork";
      const initialPhase:AppExitRequest["phase"]|"none" = phase === "none" || phase === "waitingForPreparation" || phase === "disconnectingAgents" || phase === "finishing" || phase === "awaitingDecision" || phase === "forcing" || phase === "failed" ? phase : "stoppingWork";
      const initialRequestId = params.get("requestId") || "1";
      const preparing = params.has("preparation");
      const structured = params.has("structured");
      const persistenceFailure = params.has("persistenceFailure");
      const preparationStartedAtMs = Date.now();
      const active = new URLSearchParams(location.search).has("active");
      const pendingBlocker = (requestId: string): AppExitRequest["blockers"] =>
        [{ kind: "session", title: "Agent session " + requestId, context: "Waiting for disconnect" }];
      const pendingNotice = (requestId: string) => "Agent " + requestId + " is still disconnecting.";
      const emptyRequest:AppExitRequest = { requestId: initialRequestId, revision: 0, steps: params.has("english") ? [{
        key: "project:project-a", label: "停止「项目 A」中的工作", status: "active", dependsOn: [],
      }] : [], agentTurnCount: active ? 1 : 0, processCount: 0, previewCount: 0, projectCount: active || initialPhase === "awaitingDecision" ? 1 : 0, blockers: [], failures: [], notices: [], phase: initialPhase === "none" ? "stoppingWork" : initialPhase };
      window.request = initialPhase === "none" ? null : { ...emptyRequest,
        blockers: initialPhase === "awaitingDecision" ? pendingBlocker(initialRequestId) : [],
        notices: initialPhase === "awaitingDecision" ? [pendingNotice(initialRequestId)] : [],
        failures: structured ? ["Project ownership unavailable", "Agent disconnect failed"] : persistenceFailure ? ["Turn record save failed"] : initialPhase === "failed" ? ["Project ownership unavailable"] : [],
        diagnostics: persistenceFailure ? [{code: 70043, message: "Turn record save failed", data: {errorId: "save-occurrence", context: {turnId: "turn-a"}, sources: [{code: "STORAGE_WRITE", message: "Turn record could not be saved"}]}}] : structured ? [
          {code: 70041, message: "Project ownership unavailable", data: {errorId: "ownership-occurrence", context: {projectId: "project-a"}, sources: [{code: "OWNERSHIP", message: "Project writer was lost"}]}},
          {code: 70042, message: "Agent disconnect failed", data: {errorId: "disconnect-occurrence", context: {sessionId: "session-b"}, sources: [{code: "ACP_STOP", message: "Agent connection did not close"}]}}
        ] : [] };
      window.lookupCount = 0;
      window.emitExit = (phase, failures, requestId = window.request?.requestId || initialRequestId) => {
        window.request = { ...emptyRequest, ...window.request, requestId, phase, revision: (window.request?.revision ?? 0) + 1,
          blockers: phase === "awaitingDecision" ? pendingBlocker(requestId) : [],
          notices: phase === "awaitingDecision" ? [pendingNotice(requestId)] : [],
          failures: failures || (phase === "failed" ? ["Exit cleanup failed"] : []),
          diagnostics: phase === "failed" && params.has("english") ? [
            {code: 90001, message: "退出清理失败", data: {errorId: "english-exit", technicalDetail: "工作区清理已停止"}},
          ] : phase === "failed" ? (window.request?.diagnostics || []) : [] };
        void emit("sdable-app-exit-requested",window.request);
      };
      mockWindows("main");
      mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
          if (command === "get_startup_preparation") return {
            requestId: "storage:application", scope: "application", projectId: null,
            projectSourcePath: null, projectManagementPath: null, revision: 1,
            status: preparing ? "preparing" : "ready", lifecyclePhase: preparing ? "Preparing" : "Running", phase: preparing ? "Backup" : "Open",
            startedAtMs: preparationStartedAtMs, finishedAtMs: preparing ? null : preparationStartedAtMs + 100, error: null,
          } satisfies PreparationSnapshot;
          if (command === "get_app_exit_request") { window.lookupCount += 1; return window.request; }
            if (command === "resolve_app_exit") {
            window.resolveCalls = window.resolveCalls || [];
            window.resolveCalls.push({ requestId: stringArgument(args,"requestId"), confirmed: booleanArgument(args,"confirmed") });
            if (window.delayCancel && !booleanArgument(args,"confirmed")) return new Promise((resolve, reject) => { window.finishCancel = (fail = false) => fail ? reject(new Error("Old request cancellation failed")) : resolve(null); });
            if (window.rejectCancel && !booleanArgument(args,"confirmed")) throw new Error("Host cannot cancel cleanup in progress");
            if (window.rejectConfirm && booleanArgument(args,"confirmed")) throw {code: 70041, message: "Exit cleanup failed", data: {errorId: "ownership-occurrence", context: {phase: "disconnectingAgents"}, sources: [{code: "ACP_STOP", message: "Agent shutdown timed out"}]}};
            if (booleanArgument(args,"confirmed")) window.emitExit("stoppingWork", [], stringArgument(args,"requestId"));
            return booleanArgument(args,"confirmed") ? { stoppedProjectCount: 0, failures: [], notices: [] } : null;
          }
          if (command === "force_quit_app") {
            window.forceQuitCalls = (window.forceQuitCalls || 0) + 1;
            window.forceQuitRequestIds = [...(window.forceQuitRequestIds || []), stringArgument(args,"requestId")];
            return null;
          }
          return null;
      },{shouldMockEvents:true});
      createRoot(document.getElementById("root")!).render(<App />);
