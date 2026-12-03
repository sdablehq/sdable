import { windowGeometry } from "../../../../fixtures/tauri/window-geometry";
import {projectProjectionFixture} from "../../../../fixtures/data/project-projection.ts";
import { mockIPC,mockWindows } from "@tauri-apps/api/mocks";
import { ipcArguments,stringArgument } from "../../../../fixtures/tauri/browser-ipc.ts";
import { emit } from "@tauri-apps/api/event";
import { isRecord } from "../../../../contracts/value.ts";
import type { PreparationSnapshot } from "@desktop/types/storage";
import type { Project } from "@desktop/types/project";
import type { AppExitRequest } from "@desktop/types/appExit";
import { workspaceStore } from "@desktop/state/workspace/workspaceStore";
import { agentSessionFixture, changeFixture, changeRuntimeFixture } from "../../../../fixtures/data/domain-data";

    mockWindows("main");
    import { createRoot } from "react-dom/client";
    import App from "@desktop/App";
    import { errorReporter } from "@desktop/lib/errorReporting";
    import seed from "@desktop/fixtures/evidence-long.json";
    const previewEnabled = !new URLSearchParams(location.search).has("noPreview");
    const defaults = Object.fromEntries(seed.ipc.map(item => [item.command, item.value]));
    const projects:Project[] = ["A", "B"].map(id => ({ id, name: "Project " + id, available: true,
      sourcePath: "/source/" + id, managementPath: "/managed/" + id,
      sdablePath: "/source/" + id + "/.sdable", gitStatus: "existing" }));
    const preparation = (id:string):PreparationSnapshot => ({ requestId: "prepare:" + id, scope: id === "application" ? "application" : "project:" + id,
      projectId: id === "application" ? null : id, projectSourcePath: id === "application" ? null : "/source/" + id,
      projectManagementPath: id === "application" ? null : "/managed/" + id,
      revision: 1, status: "ready", lifecyclePhase: id === "application" ? "Running" : "Active", phase: "Open", startedAtMs: Date.now(), finishedAtMs: Date.now(), error: null });
    const boardTitles = new Map<string, string>();
    const runningCard = (projectId: string) => ({
      ...changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } }),
      change: changeFixture({ id: "change:" + projectId, projectId, stage: "Running", title: boardTitles.get(projectId) ?? "Board fact " + projectId }),
    });
    const projection = (projectId: string) => {
      const value = projectProjectionFixture({ projectId, changes: [runningCard(projectId)], matchedCount: 1, totalCount: 1 });
      value.sessions = [{
        session: agentSessionFixture({ id: "session:" + projectId, projectId, adapter: "codex", status: "disconnected", parentSessionId: null, title: "Rail fact " + projectId }),
        sessionViews: ["definition-plan"], eventCount: 1, unreadCount: 0, activeTurn: false,
      }];
      return value;
    };
    const held = new Map<string,((reason?:unknown)=>void)[]>();
    const failures = new Map<string,unknown>();
    const calls:{command:string;args:Record<string,unknown>}[]=[];
    const errors:unknown[]=[];
    const emptyExit=():AppExitRequest|null=>null;
    const fixture = {
      calls,errors,exit:emptyExit(),
      workspace() { return workspaceStore.store.getState(); },
      selectProject(projectId: string | null) { workspaceStore.selectProject(projectId); },
      boardTitle(projectId: string, title: string) { boardTitles.set(projectId, title); },
      establishDiscussion(projectId: string, sessionId: string) {
        const session = agentSessionFixture({ id: sessionId, projectId, adapter: "codex", status: "disconnected", title: "Accepted fact", parentSessionId: null });
        return emit("sdable-agent-session-established", { streamSessionId: sessionId, eventCount: 0, session, page: {
          messages: [], messageRevisions: {}, historySnapshotGeneration: 1, beforeCursor: null, hasMore: false, history: { kind: "loaded" },
          governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [],
        } });
      },
      startDiscussion(projectId: string, sessionId: string, startedAtMs: number) {
        const session = agentSessionFixture({ id: sessionId, projectId, adapter: "codex", sessionSpace: "changes", subject: null, status: "connected" });
        emit("sdable-agent-turn-started", { streamSessionId: sessionId, sessionId, startedAtMs, session });
      },
      fail(command: string, id: string, value: unknown) { failures.set(command + ":" + id, value); },
      failOnce(command:string,id:string,value:unknown) { failures.set(command + ":" + id, { once: true, value }); },
      refuse(command:string,id:string) { failures.set(command + ":" + id, { kind: "notAdmitted", reason: "applicationClosing" }); },
      clear(command:string,id:string) { failures.delete(command + ":" + id); },
      hold(command:string,id:string) { held.set(command + ":" + id, []); },
      pending(command:string,id:string) { return held.get(command + ":" + id)?.length ?? 0; },
      rejectOne(command:string,id:string,reason:unknown) { held.get(command + ":" + id)?.shift()?.(reason); },
      releaseOne(command:string,id:string) { held.get(command + ":" + id)?.shift()?.(); },
      release(command:string,id:string) { const queue = held.get(command + ":" + id); held.delete(command + ":" + id); for (const resolve of queue ?? []) resolve(); },
      emit,
      requestExit() {
        this.exit = { requestId: "1", revision: 0, steps: [], phase: "awaitingDecision", agentTurnCount: 0, processCount: 0,
          previewCount: 0, projectCount: 1, blockers: [], failures: [], notices: [] };
        return emit("sdable-app-exit-requested", this.exit);
      },
    };
    Object.assign(window,{fixture});
    errorReporter.subscribe(report => fixture.errors.push(report.error));
    const wait = async (command:string,id:string) => {
      const queue = held.get(command + ":" + id);
      if (queue) { const refused = await new Promise<unknown>(resolve => queue.push(resolve)); if (refused) throw refused; }
      const failure = failures.get(command + ":" + id);
      if (isRecord(failure) && failure.once) { failures.delete(command + ":" + id); throw failure.value; }
      if (failure) throw failure;
    };
    mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
        if (command.startsWith("plugin:window|")) return windowGeometry(command);
        fixture.calls.push({ command, args });
        if (command === "get_app_exit_request") return fixture.exit;
        if (command === "resolve_app_exit") {
          if (!args.confirmed) { failures.clear(); fixture.exit = null; return null; }
          throw Error("This fixture only tests returning to the application");
        }
        if (command === "list_projects") return structuredClone(projects);
        if (command === "get_startup_preparation") return preparation("application");
        if (command === "get_project_preparation" || command === "prepare_project") return preparation(stringArgument(args,"projectId"));
        if (command === "get_session_rail_changes") {
          const id = stringArgument(args, "projectId");
          return { items: projection(id).changes, sessions: [], nextCursor: null };
        }
        if (command === "get_project_session_page") {
          const id = stringArgument(args, "projectId");
          const sessions = projection(id).sessions;
          await wait(command, id);
          return { sessions, nextCursor: null };
        }
        if (command === "inspect_project_openspec" || command === "list_project_principles") {
          await wait(command, stringArgument(args, "projectId"));
          return structuredClone(defaults[command]);
        }
        if (command === "query_changes") {
          const id = stringArgument(args, "projectId");
          const stage = isRecord(args.query) ? args.query.stage : undefined;
          const items = stage === "Running" ? [runningCard(id)] : [];
          if (stage === "Running") await wait(command, id);
          return { items, nextCursor: null, matchedCount: items.length, totalCount: 1, version: "board:1" };
        }
        if (command === "query_change_counts") return (Array.isArray(args.queries) ? args.queries : []).map(query => ({
          matchedCount: isRecord(query) && query.stage === "Running" ? 1 : 0, totalCount: 1, hasStoppableChanges: false,
        }));
        if (command === "get_change_summary_sync_revisions") return [];
        if (command === "get_projection_invalidation_revision") return 1;
        if (command === "get_startup_diagnostics" || command === "list_project_services" || command === "get_project_service_readiness") return [];
        if (command === "get_app_update") return { phase: "idle", error: null, check: { phase: "unchecked", error: null, version: null } };
        if (command === "get_application_configuration") return { environment: previewEnabled ? "test" : "production", previewEnabled, updater: { enabled: false }, connectors: { checkIntervalSeconds: 60 } };
        if (command in defaults) return structuredClone(defaults[command]);
        return null;
    }, { shouldMockEvents: true });
    createRoot(document.getElementById("root")!).render(<App />);
