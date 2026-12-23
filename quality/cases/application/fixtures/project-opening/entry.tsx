import { windowGeometry } from "../../../../fixtures/tauri/window-geometry";
import "@desktop/styles/app.scss";
import {projectProjectionFixture} from "../../../../fixtures/data/project-projection.ts";
import {actionExecutionFixture,changeFixture,changeRuntimeFixture} from "../../../../fixtures/data/domain-data.ts";
import { mockIPC,mockWindows } from "@tauri-apps/api/mocks";
import { ipcArguments,stringArgument } from "../../../../fixtures/tauri/browser-ipc.ts";
import { emit } from "@tauri-apps/api/event";
import { isRecord } from "../../../../contracts/value.ts";
import type { PreparationSnapshot, StorageFinding } from "@desktop/types/storage";
import type { Project } from "@desktop/types/project";
import type { OpenSpecSpecDirectory } from "@desktop/types/semantics";
import type { ActionExecution } from "@desktop/types/action";
import { projectScopes } from "@desktop/lib/desktop";
import { agentDefinitionFixture, agentMetadataEntryFixture, agentModelFixture, agentProbeFixture, agentSessionFixture, agentTurnFixture, sessionEventFixture } from "../../../../fixtures/data/domain-data.ts";
import { intentFixture } from "../../../../fixtures/data/intent.ts";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime.ts";
import { workspaceStore } from "@desktop/state/workspace/workspaceStore";

      mockWindows("main");
    import { createRoot } from "react-dom/client";
      import App from "@desktop/App";
      import seed from "@desktop/fixtures/evidence-long.json";

      const defaults: Record<string, unknown> = Object.fromEntries(seed.ipc.map(item => [item.command, item.value]));
      const projects:Project[] = ["A", "B"].map(id => ({
        id, name: "Project " + id, sourcePath: "/source/" + id,
        sdablePath: "/source/" + id + "/.sdable",
        managementPath: "/managed/" + id, gitStatus: "existing", available: true,
      }));
      const now = Date.now();
      const storageCase = new URLSearchParams(window.location.search).get("storageCase");
      const draftDetail = new URLSearchParams(window.location.search).has("draft-detail");
      const contextChoice = new URLSearchParams(window.location.search).has("context-choice");
      const replacementReason = "Project maintenance pending: original-A (Sealed). Preserve the original files and receipt; settle this request in its original environment.";
      const objectMaintenance = storageCase === "object-prepared" || storageCase === "object-completed";
      const originalRequest: NonNullable<StorageFinding["originalRequest"]> = objectMaintenance
        ? { requestId: "json-upgrade-" + "b".repeat(64), phase: storageCase === "object-completed" ? "completed" : "prepared" }
        : { requestId: "a".repeat(48), phase: "restoreStarted" };
      const unsupportedApp = "Unsupported application database layout 6; only the formal v1 baseline is supported";
      const pendingStore = { store: "project.maintenance", class: "pending", sourceVersion: null, targetVersion: "1", detail: replacementReason,
        diagnostics: { code: 20513, message: replacementReason, data: { module: "project", scenario: "projectPreparation", technicalDetail: replacementReason,
          context: { requestId: "original-A", phase: "sealed" } } } } satisfies StorageFinding["stores"][number];
      const blockedError = (id: string): PreparationSnapshot["error"] => {
        if (id === "application" && (storageCase === "app-restore" || objectMaintenance)) {
          const reason = `Application request ${originalRequest.requestId} (${originalRequest.phase}): use its original environment; original data was preserved`;
          return { code: 90512, message: reason, data: { module: "system", scenario: "startupPreparation", technicalDetail: reason, context: originalRequest } };
        }
        if (id === "application" && storageCase === "unknown") {
          return { code: 90512, message: "应用数据准备失败，请查看具体原因。", data: { module: "system", scenario: "startupPreparation",
            technicalDetail: unsupportedApp, sources: [{ message: unsupportedApp }] } };
        }
        if (id === "A" && storageCase === "replacement") {
          const store = pendingStore;
          return { code: 20513, message: "项目数据准备失败，请查看具体原因。", data: { module: "project", scenario: "projectPreparation",
            technicalDetail: "Project storage is not eligible for automatic preparation", context: { projectId: id, class: store.class, stores: [store] },
            sources: [{ message: store.detail }] } };
        }
        return { code: 24117, message: "Project integrity check failed", data: { module: "project_storage", scenario: "preparation",
          technicalDetail: "Project integrity check failed", context: { projectId: id, store: "data/project.sqlite3" },
          sources: [{ message: "Invalid checksum" }] } };
      };
      const snapshot = (id:string, status:PreparationSnapshot["status"] = "ready", phase = "Open", revision = 1):PreparationSnapshot => ({
        requestId: "request:" + id, scope: id === "application" ? "application" : "project:" + id,
        projectId: id === "application" ? null : id,
        projectSourcePath: id === "application" ? null : "/source/" + id,
        projectManagementPath: id === "application" ? null : "/managed/" + id,
        revision, status, lifecyclePhase: status === "ready" ? id === "application" ? "Running" : "Active" : status === "removed" ? "Inactive" : "Preparing", phase, startedAtMs: now,
        finishedAtMs: status === "preparing" ? null : now + 100,
        error: status === "blocked" ? blockedError(id) : null,
      });
      const held = new Map<string,{queue:(()=>void)[]}>();
      const failures = new Map<string,string>();
      const calls:{command:string;args:Record<string,unknown>}[]=[];
      const sessionTitles:Record<string,string>={};
      const finishedChild = new URLSearchParams(location.search).has("global-child") && agentSessionFixture({
        id: "finished:A", projectId: "A", parentSessionId: "session:A", sessionSpace: "changes", subject: null,
        adapter: "codex", status: "disconnected", title: "核对清单", delegatedTask: "核对已完成的清单", delegatedOrder: 1,
      });
      if (finishedChild) {
        const intents = intentFixture();
        defaults.get_agent_intents = intents;
        defaults.get_agent_catalog = {
          entries: { codex: agentMetadataEntryFixture({ adapter: "codex", probe: agentProbeFixture({ id: "codex" }),
            runtimeFingerprint: intents.resolutions.discuss.selection!.runtimeFingerprint,
            models: [agentModelFixture({ id: "model", name: "Model", isDefault: true })] }) },
          configurationRevision: "fixture",
          definitions: [agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational" })],
          permissionModes: intents.permissionModes, initializationStates: { codex: "ready" },
          modelDiscovery: { codex: { state: "ready", detail: null } }, conversationAvailable: { codex: true },
        };
      }
      const navigationResults: string[] = [];
      const summaryRevisions: Record<string, number> = {};
      const boardTitles: Record<string, string> = {};
      const actions: Record<string, ActionExecution> = {};
      const specDirectories: Record<string, OpenSpecSpecDirectory> = {};
      const specContents: Record<string, Record<string, string>> = {};
      const appBlocked = new URLSearchParams(window.location.search).has("blockedApplication");
      const preparations:Record<string,PreparationSnapshot>={application:appBlocked ? snapshot("application", "blocked", "Inspect") : snapshot("application"),A:snapshot("A"),B:snapshot("B"),C:snapshot("C")};
      const fixture = {
        projects,calls,revision:0,sessionTitles,
        navigationResults() { return navigationResults; },
        completeParent() {
          return emit("sdable-agent-turn-updated", agentTurnFixture({ id: "parent-turn", eventId: "parent-reply",
            sessionId: "session:A", status: "completed", phase: "terminal", outcome: "completed", finishedAtMs: 3 }));
        },
        nodeCommand: new URLSearchParams(window.location.search).has("no-node") ? null : "/fixture/node",
        removeSelectedNode() { this.nodeCommand = "/removed/node"; },
        selectProject(projectId: string | null) { workspaceStore.selectProject(projectId); },
        specCatalog(keys: string[], projectId = "A") {
          const entries = keys.map(capability => ({
            key: capability + "/spec", title: capability.split("/").at(-1) + " Specification",
            path: "openspec/specs/" + capability + "/spec.md",
          }));
          specDirectories[projectId] = { specsRoot: "openspec/specs", entries };
          specContents[projectId] = Object.fromEntries(entries.map(entry => [
            entry.key, projectId + ":" + entry.key.replace(/\/spec$/, ""),
          ]));
        },
        proposedSpecs() { return workspaceStore.read("A").changeCreationDraft.specKeys; },
        rememberDetail(projectId: string, changeId: string) {
          workspaceStore.selectChange(projectId, changeId);
          workspaceStore.selectView(projectId, "detail");
        },
        rememberSession(projectId: string, sessionId: string) {
          workspaceStore.selectChat(projectId, { kind: "established", sessionId });
          workspaceStore.selectView(projectId, "chat");
        },
        updateSession(id:string,title:string) {
          this.sessionTitles[id] = title;
          this.revision++;
          emit("sdable-projection-invalidated",{revision:this.revision,domain:"session",projectId:id,resourceId:"session:" + id});
        },
        publishBoardActivity(id: string, title: string, revision: number, deliver = true) {
          summaryRevisions[id] = revision;
          boardTitles[id] = title;
          if (!deliver) return;
          emit("sdable-change-summaries-changed", {
            projectId: id, revision, changeId: "change:" + id, summary: projection(id).changes[0],
          });
          this.revision++;
          emit("sdable-projection-invalidated", {
            projectId: id, revision: this.revision, domain: "change", resourceId: "change:" + id, coordinatorOnly: true,
          });
        },
        publishExecution(projectId: string, action: Partial<ActionExecution>, deliver = true) {
          const execution = actionExecutionFixture({
            id: "execution:known", projectId, changeId: "change:" + projectId,
            kind: "implementChange", status: "active", steps: [{ key: "implement", status: "active" }],
            ...action,
          });
          actions[projectId] = execution;
          if (deliver) emit("sdable-action-execution-progress", execution);
        },
        executionRevision(projectId: string, id: string) {
          return projectScopes.scope(projectId).store.getState().facts.executions
            .find(action => action.id === id)?.revision ?? null;
        },
        preparation:preparations,
        hold(command:string,id:string) { held.set(command + ":" + id, { queue: [] }); },
        pending(command:string,id:string) { return held.get(command + ":" + id)?.queue.length ?? 0; },
        releaseAt(command:string,id:string,index:number) {
          held.get(command + ":" + id)?.queue.splice(index, 1)[0]?.();
        },
        release(command:string,id:string) {
          const entry = held.get(command + ":" + id);
          held.delete(command + ":" + id);
          for (const finish of entry?.queue ?? []) finish();
        },
        fail(command:string,id:string,message:string) { failures.set(command + ":" + id, message); },
        clearFailure(command:string,id:string) { failures.delete(command + ":" + id); },
        publish(id:string,status:PreparationSnapshot["status"],phase:string,revision:number,shouldEmit = true, requestId?: string) {
          const value = snapshot(id, status, phase, revision);
          if (requestId) value.requestId = requestId;
          this.preparation[id] = value;
          if (shouldEmit) emit("sdable-storage-preparation",value);
        },
        composerDraft(id:string,text:string) { workspaceStore.editComposerDrafts(id, text ? { draft: text } : {}); },
        draftOf(id:string) { return workspaceStore.read(id).composerDrafts.draft ?? ""; },
        creationDraft(id:string,patch:Record<string,unknown>) { workspaceStore.editCreationDraft(id, current => ({ ...current, ...patch })); },
        creationDraftOf(id:string) { return workspaceStore.read(id).changeCreationDraft; },
        establishLiveSession(id:string) {
          const session = agentSessionFixture({ id: "live:" + id, projectId: id, sessionSpace: "changes", subject: null, adapter: "codex", status: "connected", title: "Live session " + id });
          projectScopes.scope(id).store.setState(state => ({ facts: { ...state.facts,
            sessions: [...state.facts.sessions.filter(item => item.id !== session.id), session] } }));
        },
        sessionStatus(id:string) { return projectScopes.scope(id).store.getState().facts.sessions[0]?.status ?? null; },
        selectedProject() { return workspaceStore.store.getState().selectedProjectId; },
        completeClose(id:string,shouldEmit = true) {
          const current = this.preparation[id];
          if (!current) throw new Error("Missing preparation for " + id);
          const next: PreparationSnapshot = { ...current, revision: current.revision + 1, status: "closed", lifecyclePhase: "Inactive", phase: "Open", error: current.error,
            projectClose: { ...(current.projectClose ?? { requestId: "close:" + id, handoff: false, preparationPending: false, state: "closing" }), state: "completed", error: current.projectClose?.error ?? null, failedPhase: null } };
          this.preparation[id] = next;
          if (shouldEmit) emit("sdable-storage-preparation", next);
          return next;
        },
        failClose(id:string,message = "Project close failed") {
          const current = this.preparation[id];
          if (!current) throw new Error("Missing preparation for " + id);
          const error = { code: 24117, message, data: { module: "project", scenario: "projectClose", technicalDetail: message } };
          const next: PreparationSnapshot = { ...current, revision: current.revision + 1, status: "blocked", lifecyclePhase: "Closing", error,
            projectClose: { ...(current.projectClose ?? { requestId: "close:" + id, handoff: false, preparationPending: false, state: "closing" }), state: "failed", failedPhase: "closing", error } };
          this.preparation[id] = next;
          emit("sdable-storage-preparation", next);
          return next;
        },
      };
      Object.assign(window,{fixture});
      const wait = async (command:string,id:string) => {
        const entry = held.get(command + ":" + id);
        if (entry) await new Promise<void>(resolve => entry.queue.push(resolve));
        const message = failures.get(command + ":" + id);
        if (message) throw new Error(message);
      };
      const changeStage = draftDetail ? "Draft" : "Running";
      const runtimeFor = () => {
        const runtime = draftDetail
          ? changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } })
          : changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } });
        if (draftDetail) runtime.capabilities = { ...runtime.capabilities, editDraft: { status: "allowed" } };
        return runtime;
      };
      const projection = (id:string) => {
        const value = projectProjectionFixture({projectId:id,changes:[{...runtimeFor(),change:changeFixture({id:"change:"+id,projectId:id,stage:changeStage})}],matchedCount:1,totalCount:1});
        value.projectId = id;
        value.revision = fixture.revision;
        value.sessions = [{
          session: agentSessionFixture({ id: "session:" + id, projectId: id, sessionSpace: "changes", subject: null,
            adapter: "codex", status: "disconnected", title: fixture.sessionTitles[id] ?? "Session fact " + id,
            revision: fixture.revision, parentSessionId: null,
            ...(finishedChild ? { trigger: "changesNewSession" as const, model: "model", providerSessionId: "provider:A" } : {}) }),
          sessionViews: ["definition-plan"], eventCount: 1, unreadCount: 0, activeTurn: false,
        }];
        value.changes = value.changes.map(item => ({ ...item, change: {
          ...item.change, id: "change:" + id, projectId: id, title: boardTitles[id] ?? "Board fact " + id,
        }}));
        return value;
      };
      mockIPC(async(command,payload)=>{const args=ipcArguments(payload);
        if (command.startsWith("plugin:window|")) return windowGeometry(command);
          fixture.calls.push({ command, args });
          if (command === "get_app_exit_request") return null;
          if (command === "start_workspace_agent_discovery") {
            await wait(command, "workspace");
            return null;
          }
          if (command === "inspect_runtime_storage") return { schemaVersion: 1, planId: "runtime-fixture", maintenanceAvailable: true, status: "ready", entries: [], blockers: [] };
          if (command === "inspect_storage_status") {
            const base = { path: "/app/state/app.sqlite3", projectId: null, projectName: null, version: 1, error: null, stores: [] };
            const application: StorageFinding = { ...base, scope: "application",
              status: appBlocked ? null : "current", error: fixture.preparation.application?.error ?? null };
            if (objectMaintenance) return [
              { ...application, version: null, originalRequest },
              { ...base, scope: "removal", version: null, status: "missing" },
              { ...base, scope: "registry", version: null, status: "missing" },
            ] satisfies StorageFinding[];
            if (storageCase === "unknown") return [
              { ...application, version: 6, status: "unknown" },
              { ...base, version: 6, scope: "removal", status: "unknown" },
              { ...base, version: null, scope: "registry", status: "unknown" },
            ] satisfies StorageFinding[];
            const isOldApp = storageCase === "app-restore";
            return [
              isOldApp ? { ...application, status: "unknown", version: 6, originalRequest } : application,
              { ...base, scope: "removal", version: isOldApp ? 6 : 1, status: "pending" },
              ...projects.map((project): StorageFinding => {
                const row: StorageFinding = { ...base, scope: "project", projectId: project.id, projectName: project.name,
                  path: project.managementPath, version: null, status: "current" };
                if (project.id !== "A") return row;
                if (storageCase === "replacement") return { ...row, status: "pending", stores: [pendingStore] };
                return { ...row, status: "corrupt" };
              }),
            ] satisfies StorageFinding[];
          }
          if (command === "get_startup_preparation") return fixture.preparation.application;
          if (command === "list_projects") return structuredClone(projects);
          if (command === "get_application_configuration") return {
            environment: "production", updater: { enabled: false },
            connectors: { catalogPackage: "@sdable/connector-catalog", catalogTag: "stable",
              checkIntervalSeconds: 21600, npmRegistry: "https://registry.npmjs.org/" },
            previewEnabled: new URLSearchParams(window.location.search).has("with-preview"),
          };
          if (command === "read_empty_initiatives") return [];
          if (command === "read_exploration") {
            const id = stringArgument(args, "projectId");
            if ((args.query as { kind: string }).kind === "catalog") return {
              experiments: [],
              changes: new URLSearchParams(location.search).has("with-overview") ? [
                { id: "change:" + id, title: boardTitles[id] ?? "Board fact " + id, stage: "Running", running: true, pending: true },
                { id: "active", title: "Working", stage: "Running", running: true, pending: false },
                { id: "waiting", title: "Idle", stage: "Running", running: false, pending: false },
                { id: "review", title: "Review", stage: "Ready", running: false, pending: false },
                { id: "closed", title: "Closed", stage: "Done", running: true, pending: true },
              ] : [],
              conversations: [], experimentSpaces: [], changeSpaces: [], experimentChanges: [], references: [],
            };
            return { spaces: [], profiles: [], links: [] };
          }
          if (command === "get_projection_invalidation_revision") return fixture.revision;
          if (command === "get_global_session_projection") throw { code: 30130,
            data: { module: "session", scenario: command, technicalDetail: "Project Session store is unavailable: B" },
            message: "读取全局会话投影失败。" };
          if (command === "pick_project_folder") return "/source/C";
          if (command === "inspect_project_git") return ["HEAD", "main", "release"];
          if (command === "read_project_openspec_governance") return { mode: "external", schema: "schema-a" };
          if (command === "configure_project_openspec_schema") {
            const schema = stringArgument(args, "schema");
            return { mode: schema === "sdable-schema-v1" ? "sdable" : schema === "spec-driven" ? "pure" : "external", schema };
          }
          if (command === "inspect_project_intake") return new URLSearchParams(window.location.search).has("intake-existing")
            ? { sourcePath: "/source/C", directoryState: "existing", sdable: "existing", git: "existing", openSpec: "existing" }
            : { sourcePath: "/source/C", directoryState: "empty", sdable: "willCreate", git: "willCreate", openSpec: "willCreate" };
          if (command === "register_project") {
            await wait(command, "C");
            const project:Project = { id: "C", name: "Project C", sourcePath: "/source/C", sdablePath: "/source/C/.sdable",
              managementPath: "/managed/C", gitStatus: "initialized", available: true };
            if (!projects.some(item => item.id === "C")) projects.push(project);
            return structuredClone(project);
          }
          if (command === "get_startup_diagnostics") return [];
          if (command === "get_app_update") return {
            phase: "disabled", disabledReason: null, version: null, downloaded: 0, total: null,
            error: null, confirmation: null, check: { phase: "idle", version: null, error: null },
          };
          if (command === "close_project_activation" || command === "retry_project_activation_close") {
            const id = stringArgument(args,"projectId");
            const activation = stringArgument(args,"activationRequestId");
            const requestId = stringArgument(args,"requestId");
            const current = fixture.preparation[id];
            if (!current || current.requestId !== activation) throw new Error("Project activation is no longer current");
            await wait(command, id);
            if (command === "retry_project_activation_close") {
              const existing = current.projectClose;
              if (!existing || existing.requestId !== requestId || existing.handoff) throw new Error("Original Project close request identity changed");
              if (existing.state === "completed") return structuredClone(current);
              const closing = existing.failedPhase === "closing";
              const retried: PreparationSnapshot = { ...current, revision: current.revision + 1, status: "preparing",
                lifecyclePhase: closing ? "Closing" : "Quiescing", phase: "Open", error: current.error,
                projectClose: { ...existing, state: closing ? "closing" : "quiescing", failedPhase: null, error: existing.error ?? null } };
              fixture.preparation[id] = retried;
              emit("sdable-storage-preparation", retried);
              return structuredClone(retried);
            }
            if (current.projectClose && current.projectClose.state !== "failed" && !current.projectClose.handoff) return structuredClone(current);
            const next: PreparationSnapshot = { ...current, revision: current.revision + 1, status: current.status === "blocked" ? "ready" : current.status,
              lifecyclePhase: "Quiescing", phase: "Open", error: null,
              projectClose: { requestId, state: "quiescing", error: null, preparationPending: false, handoff: false, failedPhase: null } };
            fixture.preparation[id] = next;
            emit("sdable-storage-preparation", next);
            return structuredClone(next);
          }
          if (command === "unregister_project") {
            const id = stringArgument(args, "projectId");
            await wait(command, id);
            return structuredClone(projects.find(project => project.id === id) ?? null);
          }
          if (command === "get_project_preparation" || command === "prepare_project") {
            await wait(command, stringArgument(args,"projectId"));
            return fixture.preparation[stringArgument(args,"projectId")];
          }
          if (command === "get_node_runtime_status" || command === "probe_openspec_runtime" || command === "choose_node_runtime") {
            if (command === "probe_openspec_runtime" && !fixture.nodeCommand) fixture.nodeCommand = "/discovered/node";
            if (command === "choose_node_runtime") fixture.nodeCommand = "/selected/node";
            const node = { available: Boolean(fixture.nodeCommand), supported: Boolean(fixture.nodeCommand), command: fixture.nodeCommand, version: null, minimumVersion: "22.20.0", source: "selected", npm: null };
            return { checks: [], node, executionBasis: null, nodeCandidates: [node], nodeSelection: "selected", cliAvailable: true, cliPath: "/fixture/openspec", cliVersion: "fixture" };
          }
          if (command === "initialize_project_openspec") {
            await wait(command, stringArgument(args,"projectId"));
            if (fixture.nodeCommand === "/removed/node") throw new Error("Cannot start /removed/node");
            return { initialized: true, alreadyPresent: false, cliVersion: "fixture", files: [] };
          }
          if (command === "retry_project_preparation") {
            fixture.publish(stringArgument(args,"projectId"), "preparing", "Inspect", 3);
            return fixture.preparation[stringArgument(args,"projectId")];
          }
          if (command === "get_session_rail_changes") {
            const id = stringArgument(args, "projectId");
            await wait(command, id);
            return { items: projection(id).changes, sessions: [], nextCursor: null };
          }
          if (command === "get_project_related_projection") {
            const current = projection(stringArgument(args, "projectId"));
            return { sessions: current.sessions };
          }
          if (command === "get_project_session_page") {
            const id = stringArgument(args, "projectId");
            await wait(command, id);
            if (finishedChild && id === "A") return {
              sessions: [{ session: { id: "session:A", projectId: id, title: "Session fact A", sessionSpace: "changes",
                lastError: "root failed" }, children: [finishedChild] }], nextCursor: null,
            };
            return { sessions: projection(id).sessions, nextCursor: null };
          }
          if (finishedChild && command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({
            sessionId: typeof args.sessionId === "string" ? args.sessionId : null,
          });
          if (finishedChild && command === "list_session_messages") return { messages: [], paused: false, error: null };
          if (finishedChild && command === "read_project_plan_entry") return { epoch: "fixture-epoch", sessionRevision: 0, available: false };
          if (command === "list_agent_turns" && finishedChild) return args.sessionId === finishedChild.id
            ? [agentTurnFixture({ id: "turn:finished", eventId: "finished", sessionId: finishedChild.id,
              status: "completed", phase: "terminal", outcome: "completed", finishedAtMs: 2 })] : [];
          if (command === "list_agent_events" && finishedChild) return {
            messages: args.sessionId === finishedChild.id ? [sessionEventFixture({ eventId: "finished-reply",
              sequence: 1, kind: "assistantMessage", content: "清单已核对完毕。" })]
              : [sessionEventFixture({ eventId: "parent-reply", sequence: 1, kind: "assistantMessage", content: "父会话独有正文" })],
            history: { kind: "loaded" }, historySnapshotGeneration: 1, messageRevisions: {}, beforeCursor: null, hasMore: false,
            governanceEvents: [], governanceReadThroughSequence: null, definitionSaveCommands: [], definitionSaveResults: [],
          };
          if (command === "get_session_navigation_projection") {
            const id = stringArgument(args, "projectId");
            const sessionId = stringArgument(args, "sessionId");
            await wait(command, id);
            if (finishedChild && sessionId === finishedChild.id) {
              await wait(command, sessionId);
              navigationResults.push(sessionId);
              return { session: finishedChild, sessionViews: [], eventCount: 2, unreadCount: 0, activeTurn: false };
            }
            const target = projection(id).sessions.find((row) => row.session.id === sessionId);
            if (!target) throw new Error("Unknown fixture Session");
            if (finishedChild) navigationResults.push(sessionId);
            return target;
          }
          if (command === "get_change_projection") {
            const id = stringArgument(args, "projectId");
            const changeId = stringArgument(args, "changeId");
            await wait(command, id);
            const detail = {
              ...runtimeFor(),
              change: changeFixture({ id: changeId, projectId: id, title: "Restored Change " + id, stage: changeStage, contextChangeIds: [] }),
              actionExecutions: actions[id]?.changeId === changeId ? [actions[id]] : [],
            };
            return detail;
          }
          if (command === "get_change_summary_sync_revisions") return Object.entries(summaryRevisions)
            .map(([projectId, revision]) => ({ projectId, revision }));
          if (command === "query_change_counts") return (Array.isArray(args.queries) ? args.queries : []).map((query) => {
            const size = isRecord(query) && query.stage === changeStage ? 1 : 0;
            return { matchedCount: size, totalCount: size, hasStoppableChanges: false };
          });
          if (command === "inspect_project_openspec") {
            const projectId = stringArgument(args,"projectId");
            await wait(command, projectId);
            return structuredClone(specDirectories[projectId] ?? defaults[command]);
          }
          if (command === "read_project_openspec_document") {
            const projectId = stringArgument(args,"projectId");
            const key = stringArgument(args,"key");
            await wait(command, projectId + ":" + key);
            const content = specContents[projectId]?.[key];
            if (content === undefined) throw new Error("Unknown fixture Spec: " + projectId + ":" + key);
            return {
              path: "openspec/specs/" + key.replace(/\/spec$/, "") + "/spec.md", key,
              title: key.replace(/\/spec$/, "").split("/").at(-1) + " Specification", fingerprint: "fixture",
              requirements: [{ title: "Requirement", content, scenarios: [{ title: "Scenario", content }] }],
            };
          }
          if (command === "list_project_principles") {
            await wait(command, stringArgument(args,"projectId"));
            return structuredClone(defaults[command]);
          }
          if (command === "query_changes") {
            const projectId = stringArgument(args,"projectId");
            await wait(command, projectId);
            const query = isRecord(args.query) ? args.query : {};
            const base = projection(projectId).changes;
            let items = typeof query.stage === "string"
              ? base.filter(item => item.change.stage === query.stage)
              : base.filter(item => !query.excludeStage || item.change.stage !== query.excludeStage);
            if (contextChoice && typeof query.stage !== "string" && query.excludeStage) {
              items = [...items, { ...base[0], change: { ...base[0]!.change, id: "change:" + projectId + "-related", title: "Related change " + projectId } }];
            }
            return { items, nextCursor: null, matchedCount: items.length, totalCount: items.length, version: "fixture:1" };
          }
          if (command === "get_app_update") return { phase: "current", version: null, downloaded: 0, total: null, error: null, confirmation: null };
          if (command in defaults) return structuredClone(defaults[command]);
          return null;
      }, { shouldMockEvents: true });
      createRoot(document.getElementById("root")!).render(<App />);
