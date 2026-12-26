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
    const layerCase = new URLSearchParams(location.search).has("conversation-layer");
    let needsReply = false;
    const railReading = new URLSearchParams(location.search).has("rail-reading");
    const defaults = Object.fromEntries(seed.ipc.map(item => [item.command, item.value]));
    const projects:Project[] = ["A", "B"].map(id => ({ id, name: "Project " + id, available: true,
      sourcePath: "/source/" + id, managementPath: "/managed/" + id,
      sdablePath: "/source/" + id + "/.sdable", gitStatus: "existing" }));
    const preparation = (id:string):PreparationSnapshot => ({ requestId: "prepare:" + id, scope: id === "application" ? "application" : "project:" + id,
      projectId: id === "application" ? null : id, projectSourcePath: id === "application" ? null : "/source/" + id,
      projectManagementPath: id === "application" ? null : "/managed/" + id,
      revision: 1, status: "ready", lifecyclePhase: id === "application" ? "Running" : "Active", phase: "Open", startedAtMs: Date.now(), finishedAtMs: Date.now(), error: null });
    const boardTitles = new Map<string, string>();
    const visions = new Map<string, string>();
    const cancelled = new Map<string, number>();
    const cancelledCard = (projectId: string) => {
      const runtime = changeRuntimeFixture({ state: { stage: "cancelled" } });
      runtime.capabilities.remove = { status: "allowed" };
      return { ...runtime, change: changeFixture({ id: "cancelled:" + projectId, projectId,
        title: "Only cancelled item", stage: "Cancelled", stageEnteredAtMs: Date.now() - 86_400_000 }) };
    };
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
    const railRows = (projectId: string, sessionSpace: "changes" | "settings") =>
      Array.from({ length: 40 }, (_, index) => ({
        session: agentSessionFixture({ id: `${projectId}-${sessionSpace}-${index}`, projectId, sessionSpace, adapter: "codex",
          status: "disconnected", title: `${sessionSpace} design ${projectId} #${index}` }),
        eventCount: 1, unreadCount: 0, activeTurn: false, sessionViews: [],
      }));
    const failures = new Map<string,unknown>();
    const calls:{command:string;args:Record<string,unknown>}[]=[];
    const errors:unknown[]=[];
    const emptyExit=():AppExitRequest|null=>null;
    const fixture = {
      calls,errors,exit:emptyExit(),
      completeSession(sessionId: string) {
        return emit("sdable-agent-turn-updated", { id: "finished:" + sessionId, sessionId, phase: "terminal", status: "completed", outcome: "completed" });
      },
      setPending(value: boolean) {
        needsReply = value;
        return emit("sdable-exploration-updated", { projectId: "A", agent: true });
      },
      workspace() { return workspaceStore.store.getState(); },
      selectProject(projectId: string | null) { workspaceStore.selectProject(projectId); },
      boardTitle(projectId: string, title: string) { boardTitles.set(projectId, title); },
      seedCancelled(projectId: string) { cancelled.set(projectId, 1); },
      vision(projectId: string, content: string) { visions.set(projectId, content); },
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
        if (command === "read_empty_initiatives") return [];
        if (layerCase && (command === "get_session_navigation_projection" || command === "get_project_related_projection")) {
          const row = projection("A").sessions[0]!;
          return command === "get_session_navigation_projection" ? row : { revision: 1, sessions: [row] };
        }
        if (command === "read_exploration") {
          if (layerCase && (args.query as { kind: string }).kind === "catalog") return {
            experiments: [{ id: "test", title: "删除确认框", space: "", source: "session:A", revision: 1, created: 10, finished: null, versions: [] }],
            conversations: [{ id: "session:A", title: "Rail fact A", space: null, pending: needsReply, running: false }],
          };
          if ((args.query as { kind: string }).kind === "catalog") return {
            experiments: [], changes: [], conversations: [], experimentSpaces: [], changeSpaces: [], experimentChanges: [], references: [],
          };
          return { spaces: [], profiles: [], links: [] };
        }
        if (command === "read_project_vision") {
          const id = stringArgument(args, "projectId");
          const content = visions.get(id);
          await wait(command, id);
          return content === undefined ? null : { path: "/source/" + id + "/VISION.md", content };
        }
        if (command === "get_startup_preparation") return preparation("application");
        if (command === "get_project_preparation" || command === "prepare_project") return preparation(stringArgument(args,"projectId"));
        if (command === "get_session_rail_changes") {
          const id = stringArgument(args, "projectId");
          if (railReading) {
            await wait(command, id);
            return { items: Array.from({ length: 10 }, (_, index) => ({
              change: { ...runningCard(id).change, id: `work:${id}:${index}`, title: `Working ${id} #${index}` },
              workRound: { round: { roundId: `round:${index}`, ordinal: 0, role: "worker", expectedOutcome: "readyOrBlockerCommand" },
                playing: true, working: true, awaitingHuman: false, workerSessionId: `worker:${index}`,
                latestSessionId: `worker:${index}`, boundSessionIds: [`worker:${index}`] },
            })), sessions: [], nextCursor: null };
          }
          return { items: projection(id).changes, sessions: [], nextCursor: null };
        }
        if (railReading && command === "get_project_related_projection" && args.sessionSpace === "settings") {
          const id = stringArgument(args, "projectId");
          await wait(command, id);
          return { revision: 1, sessions: railRows(id, "settings") };
        }
        if (command === "get_project_session_page") {
          const id = stringArgument(args, "projectId");
          const sessions = projection(id).sessions;
          await wait(command, id);
          if (railReading) {
            const start = isRecord(args.cursor) ? Number(args.cursor.startedAtMs) : 0;
            const rows = railRows(id, "changes");
            const next = rows[start + 10];
            return { sessions: rows.slice(start, start + 10),
              nextCursor: next ? { startedAtMs: start + 10, sessionId: next.session.id } : null };
          }
          return { sessions, nextCursor: null };
        }
        if (command === "inspect_project_openspec" || command === "list_project_principles") {
          await wait(command, stringArgument(args, "projectId"));
          return structuredClone(defaults[command]);
        }
        if (command === "get_change_projection" && args.changeId === "cancelled:" + args.projectId) {
          return cancelledCard(stringArgument(args, "projectId"));
        }
        if (command === "remove_change") {
          const projectId = stringArgument(args, "projectId");
          cancelled.set(projectId, 0);
          await emit("sdable-change-summaries-changed", { projectId, changeId: args.changeId, revision: 1,
            previousStage: "Cancelled", membership: true, metadata: false, removed: true, total: true });
          return { remainingWorkspaceFailure: null };
        }
        if (command === "query_changes") {
          const id = stringArgument(args, "projectId");
          const stage = isRecord(args.query) ? args.query.stage : undefined;
          const items = stage === "Running" ? [runningCard(id)] : [];
          if (stage === "Running") await wait(command, id);
          if (stage === "Cancelled") {
            await wait(command, id + ":Cancelled");
            return { items: cancelled.get(id) ? [cancelledCard(id)] : [], nextCursor: null,
              matchedCount: 0, totalCount: 0, countsDeferred: true, version: "board:1" };
          }
          return { items, nextCursor: null, matchedCount: items.length, totalCount: 1, version: "board:1" };
        }
        if (command === "query_change_counts") {
          const queries = Array.isArray(args.queries) ? args.queries : [];
          if (queries.some(query => isRecord(query) && query.stage === "Cancelled")) {
            await wait(command, stringArgument(args, "projectId") + ":Cancelled");
          }
          const count = cancelled.get(stringArgument(args, "projectId"));
          return queries.map(query => {
            const stage = isRecord(query) ? query.stage : undefined;
            return stage === "Cancelled"
              ? { matchedCount: count ?? 0, totalCount: count ?? 8, hasStoppableChanges: false }
              : { matchedCount: stage === "Running" ? 1 : 0, totalCount: 1, hasStoppableChanges: false };
          });
        }
        if (command === "get_change_summary_sync_revisions") return [];
        if (command === "get_projection_invalidation_revision") return 1;
        if (command === "get_startup_diagnostics" || command === "list_project_services" || command === "get_project_service_readiness") return [];
        if (command === "get_app_update") return { phase: "idle", error: null, check: { phase: "unchecked", error: null, version: null } };
        if (command === "get_application_configuration") return { environment: previewEnabled ? "test" : "production", previewEnabled, updater: { enabled: false }, connectors: { checkIntervalSeconds: 60 } };
        if (command in defaults) return structuredClone(defaults[command]);
        return null;
    }, { shouldMockEvents: true });
    createRoot(document.getElementById("root")!).render(<App />);
