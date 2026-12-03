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
import { agentSessionFixture } from "../../../../fixtures/data/domain-data.ts";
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
      const summaryRevisions: Record<string, number> = {};
      const boardTitles: Record<string, string> = {};
      const actions: Record<string, ActionExecution> = {};
      const specDirectories: Record<string, OpenSpecSpecDirectory> = {};
      const specContents: Record<string, Record<string, string>> = {};
      const appBlocked = new URLSearchParams(window.location.search).has("blockedApplication");
      const preparations:Record<string,PreparationSnapshot>={application:appBlocked ? snapshot("application", "blocked", "Inspect") : snapshot("application"),A:snapshot("A"),B:snapshot("B"),C:snapshot("C")};
      const fixture = {
        projects,calls,revision:0,sessionTitles,
        nodeCommand: "/fixture/node",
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
      };
      Object.assign(window,{fixture});
      const wait = async (command:string,id:string) => {
        const entry = held.get(command + ":" + id);
        if (entry) await new Promise<void>(resolve => entry.queue.push(resolve));
        const message = failures.get(command + ":" + id);
        if (message) throw new Error(message);
      };
      const projection = (id:string) => {
        const value = projectProjectionFixture({projectId:id,changes:[{...changeRuntimeFixture({state:{stage:"running",activity:{kind:"idle"},attention:null,notices:[]}}),change:changeFixture({id:"change:"+id,projectId:id,stage:"Running"})}],matchedCount:1,totalCount:1});
        value.projectId = id;
        value.revision = fixture.revision;
        value.sessions = [{
          session: agentSessionFixture({ id: "session:" + id, projectId: id, sessionSpace: "changes", subject: null,
            adapter: "codex", status: "disconnected", title: fixture.sessionTitles[id] ?? "Session fact " + id,
            revision: fixture.revision, parentSessionId: null }),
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
          if (command === "get_projection_invalidation_revision") return fixture.revision;
          if (command === "get_global_session_projection") throw { code: 30130,
            data: { module: "session", scenario: command, technicalDetail: "Project Session store is unavailable: B" },
            message: "读取全局会话投影失败。" };
          if (command === "pick_project_folder") return "/source/C";
          if (command === "inspect_project_intake") return {
            sourcePath: "/source/C", directoryState: "empty",
            sdable: "willCreate", git: "willCreate", openSpec: "willCreate",
          };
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
          if (command === "get_project_preparation" || command === "prepare_project") {
            await wait(command, stringArgument(args,"projectId"));
            return fixture.preparation[stringArgument(args,"projectId")];
          }
          if (command === "get_node_runtime_status" || command === "probe_openspec_runtime" || command === "choose_node_runtime") {
            if (command === "choose_node_runtime") fixture.nodeCommand = "/selected/node";
            const node = { available: true, supported: true, command: fixture.nodeCommand, version: null, minimumVersion: "22.20.0", source: "selected", npm: null };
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
            return { sessions: projection(id).sessions, nextCursor: null };
          }
          if (command === "get_session_navigation_projection") {
            const id = stringArgument(args, "projectId");
            const sessionId = stringArgument(args, "sessionId");
            await wait(command, id);
            const target = projection(id).sessions.find((row) => row.session.id === sessionId);
            if (!target) throw new Error("Unknown fixture Session");
            return target;
          }
          if (command === "get_change_projection") {
            const id = stringArgument(args, "projectId");
            const changeId = stringArgument(args, "changeId");
            await wait(command, id);
            const detail = {
              ...changeRuntimeFixture({ state: { stage: "running", activity: { kind: "idle" }, attention: null, notices: [] } }),
              change: changeFixture({ id: changeId, projectId: id, title: "Restored Change " + id, stage: "Running" }),
              actionExecutions: actions[id]?.changeId === changeId ? [actions[id]] : [],
            };
            return detail;
          }
          if (command === "get_change_summary_sync_revisions") return Object.entries(summaryRevisions)
            .map(([projectId, revision]) => ({ projectId, revision }));
          if (command === "query_change_counts") return (Array.isArray(args.queries) ? args.queries : []).map((query) => {
            const size = isRecord(query) && query.stage === "Running" ? 1 : 0;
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
            await wait(command, stringArgument(args,"projectId"));
            const items = projection(stringArgument(args,"projectId")).changes.filter(item => item.change.stage === (isRecord(args.query) ? args.query.stage : undefined));
            return { items, nextCursor: null, matchedCount: items.length, totalCount: items.length, version: "fixture:1" };
          }
          if (command === "get_app_update") return { phase: "current", version: null, downloaded: 0, total: null, error: null, confirmation: null };
          if (command in defaults) return structuredClone(defaults[command]);
          return null;
      }, { shouldMockEvents: true });
      createRoot(document.getElementById("root")!).render(<App />);
