import type { Page } from "@playwright/test";
import type { InstallScenarioPageIpc } from "../../../../fixtures/tauri/scenario-page-ipc.ts";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import seed from "../../../../../apps/desktop/src/fixtures/evidence-long.json" with { type: "json" };
import { evidenceLongChangeProjection, evidenceLongProjectProjection } from "../../../../../apps/desktop/src/fixtures/evidence-long.ts";
import type { readDraftStartBasis } from "../../../../../apps/desktop/src/lib/changeOperationReads";
import type { ChangeGitGraph } from "../../../../../apps/desktop/src/types/change.ts";
import type { ChangeProjection } from "../../../../../apps/desktop/src/types/projection.ts";
import { agentSessionFixture, actionExecutionFixture } from "../../../../fixtures/data/domain-data.ts";
import { intentFixture } from "../../../../fixtures/data/intent.ts";

export const approvedCommit = "a".repeat(40);
export const advancedCommit = "b".repeat(40);
export const title = "统一执行确认";
export const description = "在一次明确批准中确认当前草稿与精确提交。";
export type Plan = "current" | "missing" | "stale";
type Call = { command: string; args: Record<string, unknown> };
interface ConfirmationFixture {
  calls: Call[];
  revision: number;
  commit: string;
  fail: string | null;
  emit(): Promise<void>;
}
type DelayedCommand = "get_draft_start_basis" | "approve_and_run_change";

declare global {
  interface Window {
    approveRunFixture: ConfirmationFixture;
    waitForApprovalHost?: (command: DelayedCommand) => Promise<void>;
  }
}

export async function delayHostResponse(page: Page, command: DelayedCommand) {
  const release = await page.evaluateHandle(command => {
    const response = Promise.withResolvers<void>();
    window.waitForApprovalHost = requested => requested === command ? response.promise : Promise.resolve();
    return response.resolve;
  }, command);
  return async () => {
    await release.evaluate(resolve => resolve());
    await release.dispose();
  };
}

export async function installApproveRunHost(page: Page, installScenarioPageIpc: InstallScenarioPageIpc, options: {
  plan?: Plan; drift?: boolean; dirty?: boolean; empty?: boolean; card?: boolean; locale?: "en-US" | "zh-CN";
} = {}) {
  const session = agentSessionFixture({ id: "session:confirmation", projectId: "project:evidence-long", adapter: "codex", status: "connected",
    title: "执行恢复会话", subject: { kind: "change", changeId: "change:evidence-long" }, createdStage: "Draft" });
  const action = actionExecutionFixture({ id: "action:confirmation", projectId: session.projectId, changeId: "change:evidence-long", sessionId: session.id,
    kind: "approveAndRun", domain: "change", status: "needsInput", presentation: "inline", steps: [],
    nextAction: { key: "approveAndRun", label: "Approve & Run", enabled: true }, recoverable: true });
  await installScenarioPageIpc(page, ({ seed, projectSeed, changeSeed, intents, session, action, realtime, options, approvedCommit, advancedCommit, title, description }) => {
    localStorage.setItem("sdable.locale", options.locale ?? "en-US");
    const defaults: Record<string, any> = Object.fromEntries(seed.ipc.map(item => [item.command, item.value]));
    const fixture: ConfirmationFixture = {
      calls: [], revision: 9, commit: approvedCommit, fail: null,
      emit() { return window.scenarioPageIpc.emit("sdable-projection-invalidated", { revision: Date.now(), domain: "change", projectId: "project:evidence-long", resourceId: "change:evidence-long" }); },
    };
    const submitted: typeof action[] = [];
    window.approveRunFixture = fixture;
    const projects = [defaults.list_projects[0], { ...defaults.list_projects[0], id: "project:second", name: "第二个项目", sourcePath: "/fixture/second", managementPath: "/fixture/second/.sdable", sdablePath: "/fixture/second/.sdable" }];
    function detail(projectId: string, changeId: string): ChangeProjection {
      const result = structuredClone(changeSeed);
      result.change = { ...result.change, id: changeId, projectId, title: changeId === "change:other" ? "另一个草稿" : title,
        description: options.empty ? "" : description, revision: fixture.revision, stage: "Draft", executionState: "idle", attemptId: null,
        frozenDefinition: null, candidateBasis: null, destinationRef: "main", requirements: [], requirementKeys: [], specKeys: [], specImpacts: [],
        definitionFingerprint: (options.plan ?? "current") === "current" ? "confirmed-plan" : null,
        definitionDocuments: options.plan === "missing" ? null : { proposal: "## Why\n\nCurrent plan", design: "## Decisions\n\nOne owner", tasks: "- [ ] Verify", specs: [] },
        workspace: { id: null, state: "planned", baseRef: null, baseHead: null, revision: 0 },
      };
      result.state = { stage: "draft", activity: "editable" };
      for (const capability of Object.keys(result.capabilities) as (keyof typeof result.capabilities)[]) result.capabilities[capability] = { status: "notApplicable" };
      result.capabilities.approveAndRun = { status: "allowed" }; result.capabilities.editDraft = { status: "allowed" };
      result.attempt = null;
      result.acceptExecution = null;
      return result;
    }
    function project(projectId: string) {
      const result = structuredClone(projectSeed);
      result.projectId = projectId;
      result.revision = fixture.revision;
      result.changes = ["change:evidence-long", "change:other"].map(id => {
        const { attempt: _attempt, acceptProgress: _acceptProgress, acceptObservation: _acceptObservation, actionExecutions: _actionExecutions, actionApplicability: _actionApplicability, change, ...runtime } = detail(projectId, id);
        const { description: _description, requirements: _requirements, specImpacts: _impacts, definitionDocuments: _documents, ...summary } = change;
        return { ...runtime, change: { ...summary, revision: 7, hasDescription: !options.empty } };
      });
      result.matchedCount = 2; result.totalCount = 2;
      result.sessions = options.card && session.projectId === projectId ? [{ session, sessionViews: ["definition-plan"], eventCount: 1, unreadCount: 0, activeTurn: false }] : [];
      return result;
    }
    function graph(): ChangeGitGraph {
      const observationCommit = options.drift ? advancedCommit : fixture.commit;
      return { refName: "main", observationCommit, currentCommit: fixture.commit, dirty: options.dirty ?? false,
        observationReachable: true, commitsAhead: options.drift ? 1 : 0, truncated: false,
        commits: [{ commit: fixture.commit, summary: "展示的执行提交", current: true, observed: !options.drift },
          ...(options.drift ? [{ commit: observationCommit, summary: "草稿观察提交", current: false, observed: true }] : [])] };
    }
    window.scenarioPageIpc.respond("scenario", async (command, args) => {
      fixture.calls.push({ command, args: structuredClone(args) });
      const draftStartRead = command === "get_draft_start_basis";
      const full = command === "get_change_projection" || draftStartRead ? detail(args.projectId, args.changeId) : null;
      let snapshot: unknown = full ?? (command === "get_change_git_graph" ? graph() : null);
      if (full && draftStartRead) {
        const { id, projectId, stage, revision, title, description, definitionFingerprint } = full.change;
        snapshot = revision >= args.minimumRevision && description.trim()
          ? { change: { id, projectId, stage, revision, title, description, definitionFingerprint }, graph: graph() } satisfies Awaited<ReturnType<typeof readDraftStartBasis>>
          : null;
      }
      if (command === "get_draft_start_basis" || command === "approve_and_run_change") {
        await window.waitForApprovalHost?.(command);
      }
      if (fixture.fail === command || fixture.fail?.startsWith(`${command}:`)) {
        const phase = fixture.fail.split(":")[1];
        fixture.fail = null;
        const message = phase === "draft" ? "Draft 启动依据读取失败"
          : phase === "git" ? "Git 材料读取失败" : "受控边界读取或准备失败";
        return { code: 90001, message, data: { technicalDetail: message, errorId: "fixture:approve-run-failure" } };
      }
      if (draftStartRead || snapshot) return snapshot;
      if (command === "approve_and_run_change") {
        const { nextAction: _nextAction, ...completedAction } = action;
        submitted.push({ ...completedAction, id: `action:${args.commandId}`, sourceCommandId: args.commandId, projectId: args.projectId, changeId: args.changeId, presentation: "dialog", status: "completed" });
        return { code: 0, message: "", data: { change: detail(args.projectId, args.changeId).change, services: [], sessionId: session.id } };
      }
      if (command.startsWith("plugin:window|")) {
        const name = command.split("|")[1];
        if (name === "current_monitor") return { name: "fixture", scaleFactor: 1, position: { x: 0, y: 0 }, size: { width: 1920, height: 1080 }, workArea: { position: { x: 0, y: 0 }, size: { width: 1920, height: 1080 } } };
        if (name === "inner_size" || name === "outer_size") return { width: 1280, height: 720 };
        if (name === "outer_position") return { x: 0, y: 0 };
        if (name === "is_fullscreen" || name === "is_maximized") return false;
        return null;
      }
      if (command === "read_session_realtime_snapshot") return structuredClone(realtime);
      if (command === "get_agent_interaction" || command === "get_change_interactions") return [];
      if (command === "get_agent_permission_attention" || command === "read_empty_initiatives") return [];
      if (command === "read_exploration") return args.query?.kind === "catalog"
        ? { experiments: [], changes: [], conversations: [], references: [], experimentChanges: [], experimentSpaces: [], changeSpaces: [] }
        : { links: [], profiles: [], spaces: [] };
      if (command === "read_project_plan_entry") return { epoch: "fixture", sessionRevision: 1, available: false, complete: true, anchors: [] };
      if (command === "list_projects") return projects;
      if (command === "get_project_preparation" || command === "prepare_project") return { ...defaults.get_project_preparation, projectId: args.projectId,
        projectSourcePath: projects.find(p => p.id === args.projectId)?.sourcePath, projectManagementPath: projects.find(p => p.id === args.projectId)?.managementPath };
      if (command === "get_session_rail_changes") {
        const { changes, sessions } = project(args.projectId);
        return { items: changes, sessions, nextCursor: null };
      }
      if (command === "get_session_navigation_projection") return project(args.projectId).sessions.find(row => row.session.id === args.sessionId);
      if (command === "get_change_navigation_summary") {
        const { id, projectId, title, stage, revision } = detail(args.projectId, args.changeId).change;
        return { id, projectId, title, stage, revision };
      }
      if (command === "get_project_related_projection") return { sessions: project(args.projectId).sessions };
      if (command === "query_changes") {
        const items = project(args.projectId).changes.filter(item => !args.query.stage || item.change.stage === args.query.stage);
        return { items, nextCursor: null, matchedCount: items.length, totalCount: items.length, version: `fixture:${fixture.revision}` };
      }
      if (command === "get_agent_intents") return intents;
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [] };
      if (command === "get_agent_catalog") return { entries: { codex: { adapter: "codex", needsRefresh: false,
        models: [{ id: "model", name: "Model", isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null }, supportedReasoningEfforts: [], defaultReasoningEffort: null, supportedServiceTiers: [], defaultServiceTier: null }],
        probe: { id: "codex", name: "Codex", state: "ready", chatCapable: true } } }, definitions: [], permissionModes: { codex: ["requestApproval"] },
        configurationTests: { codex: { state: "passed" } }, modelDiscovery: { codex: { state: "ready" } }, connectionStates: { codex: "connected" }, connectionDetails: {}, conversationAvailable: { codex: true } };
      if (command === "list_agent_sessions") return options.card ? [session] : [];
      if (command === "mark_agent_session_read") return session;
      if (command === "list_agent_turns") return [];
      if (command === "read_definition_materials") return {
        definitionPlans: [], governanceEvents: [], governanceReadThroughSequence: null,
        definitionSaveCommands: [], definitionSaveResults: [],
      };
      if (command === "list_agent_events") return { messages: [{ eventId: "assistant:confirmation", sequence: 1, kind: "assistantMessage", content: "", parts: [{ id: "part:confirmation", kind: "actionExecution", text: "", toolName: null, arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: action.id, status: "complete" }] }],
        messageRevisions: {}, hasMore: false, beforeCursor: null, historySnapshotGeneration: 1, history: { kind: "loaded" }, governanceEvents: [], governanceReadThroughSequence: null,
        definitionSaveCommands: [], definitionSaveResults: [] };
      if (command === "list_action_executions") {
        if (args.scope?.kind === "command") return submitted.filter(item => item.projectId === args.projectId && item.sourceCommandId === args.scope.commandId);
        if (args.scope?.kind === "action") return submitted.filter(item => item.projectId === args.projectId && item.id === args.scope.actionId);
        return options.card && args.scope?.sessionId === session.id ? [action] : [];
      }
      if (["get_startup_diagnostics", "get_project_service_readiness", "list_project_services", "list_attempt_services", "list_agent_connector_updates"].includes(command)) return [];
      if (command === "get_projection_invalidation_revision") return 1;
      if (command === "start_and_send_agent_message") return new Promise(() => {});
      return structuredClone(defaults[command] ?? null);
    });
  }, { seed, projectSeed: evidenceLongProjectProjection, changeSeed: evidenceLongChangeProjection, intents: intentFixture(), session, action, realtime: sessionRealtimeSnapshot({ epoch: "fixture", interactions: [] }), options, approvedCommit, advancedCommit, title, description });
}

export async function calls(page: Page, command: string) {
  return page.evaluate(command => window.approveRunFixture.calls.filter(call => call.command === command), command);
}
