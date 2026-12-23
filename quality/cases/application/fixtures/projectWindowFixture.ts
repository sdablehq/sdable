import { expect, type Page } from "@playwright/test";
import type { InstallScenarioPageIpc } from "../../../fixtures/tauri/scenario-page-ipc.ts";
import seed from "../../../../apps/desktop/src/fixtures/evidence-long.json" with { type: "json" };
import { evidenceLongProjectProjection, evidenceLongChangeProjection, evidenceLongVerification } from "../../../../apps/desktop/src/fixtures/evidence-long.ts";
import type { ProjectProjection, ChangeProjection } from "../../../../apps/desktop/src/types/projection.ts";

export async function installProjectWindowFixture(page: Page, installScenarioPageIpc: InstallScenarioPageIpc, options: { width?: number; height?: number; scale?: number; x?: number; y?: number; locale?: "zh-CN" | "en-US" } = {}) {
  const scale = options.scale ?? 1;
  const native = {
    scale, workArea: { position: { x: options.x ?? 0, y: options.y ?? 24 }, size: { width: (options.width ?? 1920) * scale, height: (options.height ?? 1080) * scale } },
    inner: { width: 420 * scale, height: 720 * scale }, frame: { width: 0, height: 28 * scale },
    position: { x: 30, y: 30 }, minimum: { width: 380 * scale, height: 560 * scale }, fullscreen: false, maximized: false,
    fail: null as string | null,
    calls: [] as { command: string; args: Record<string, any> }[],
    lastCallAt: Date.now(),
    hold: null as { command: string; release: Promise<void>; pending: boolean } | null,
    async manualSize(width: number, height: number) {
      native.inner = { width: width * native.scale, height: height * native.scale };
      await page.setViewportSize({ width, height });
    },
    async settled() { await expect.poll(() => Date.now() - native.lastCallAt).toBeGreaterThan(200); },
  };
  await page.setViewportSize({ width: 420, height: 720 });
  await page.exposeFunction("windowFixtureInvoke", async (command: string, args: Record<string, any> = {}) => {
    native.calls.push({ command, args });
    native.lastCallAt = Date.now();
    if (native.hold?.command === command) { native.hold.pending = true; await native.hold.release; }
    if (native.fail === command) throw new Error(`Controlled window failure: ${command}`);
    const value = args.value?.Physical;
    switch (command) {
      case "current_monitor": return { name: "simulated-monitor", scaleFactor: native.scale, position: native.workArea.position, size: native.workArea.size, workArea: native.workArea };
      case "inner_size": return native.inner;
      case "outer_size": return { width: native.inner.width + native.frame.width, height: native.inner.height + native.frame.height };
      case "outer_position": return native.position;
      case "is_fullscreen": return native.fullscreen;
      case "is_maximized": return native.maximized;
      case "set_fullscreen": native.fullscreen = args.value; return null;
      case "unmaximize": native.maximized = false; return null;
      case "set_min_size": native.minimum = value; return null;
      case "set_size":
        native.inner = value;
        await page.setViewportSize({ width: Math.round(value.width / native.scale), height: Math.round(value.height / native.scale) });
        return null;
      case "set_position": native.position = value; return null;
      default: throw new Error(`Unimplemented simulated window command: ${command}`);
    }
  });
  await installScenarioPageIpc(page, ({ fixture, projectSeed, changeSeed, verificationSeed, locale }) => {
    localStorage.setItem("sdable.locale", locale);
    const host = window as unknown as Record<string, any>;
    const defaults = Object.fromEntries(fixture.ipc.map(item => [item.command, item.value])) as Record<string, any>;
    const board: ProjectProjection = structuredClone(projectSeed);
    const first = board.changes[0];
    if (!first) throw new Error("Window fixture requires a Change summary");
    const second = structuredClone(first);
    second.change.id = "change:second";
    second.change.title = "第二个变更";
    board.changes.push(second);
    board.matchedCount = 2;
    board.totalCount = 2;
    const projects = [defaults.list_projects[0], { ...defaults.list_projects[0], id: "project:second", name: "第二个项目",
      sourcePath: "/preview/second", managementPath: "/preview/second/.sdable", sdablePath: "/preview/second/.sdable" }];
    const preparations = Object.fromEntries(projects.map(project => [project.id, { ...defaults.get_project_preparation,
      projectId: project.id, projectSourcePath: project.sourcePath, projectManagementPath: project.managementPath,
      scope: `project:${project.id}`, requestId: `request:${project.id}` }]));
    const projectProjection = (projectId: string): ProjectProjection => ({ ...board, projectId,
      changes: board.changes.map(item => ({ ...item, change: { ...item.change, projectId } })) });
    const changeProjection = (projectId: string, changeId: string): ChangeProjection => {
      const summary = projectProjection(projectId).changes.find(item => item.change.id === changeId);
      if (!summary) throw new Error(`Unknown fixture Change: ${projectId}/${changeId}`);
      const detail: ChangeProjection = structuredClone(changeSeed);
      const attemptId = changeId === second.change.id ? "attempt:second" : detail.change.attemptId;
      if (!attemptId) throw new Error(`Fixture Change has no Attempt: ${changeId}`);
      detail.change = { ...detail.change, ...summary.change, attemptId,
        requirements: detail.change.requirements.map(item => ({ ...item, changeId })) };
      if (detail.attempt) detail.attempt = { ...detail.attempt,
        id: attemptId, projectId, changeId };
      return detail;
    };
    host.windowFixture = {
      projects, calls: [],
      blockProject(projectId: string) {
        const payload = { ...preparations[projectId], revision: preparations[projectId].revision + 1, status: "blocked", phase: "Inspect",
          error: { code: 24117, message: "受控的项目准备失败", data: { technicalDetail: "Simulated project recovery entry" } } };
        preparations[projectId] = payload;
        return window.scenarioPageIpc.emit("sdable-storage-preparation", payload);
      },
      recoverProject(projectId: string) { preparations[projectId] = { ...preparations[projectId], status: "ready", phase: "Open", revision: preparations[projectId].revision + 1, error: null }; },
      refresh() { return window.scenarioPageIpc.emit("sdable-projection-invalidated", { revision: 2, domain: "project", projectId: projects[0].id }); },
    };
    window.scenarioPageIpc.respond("base", async (command, args) => {
      host.windowFixture.calls.push({ command, args });
      if (command.startsWith("plugin:window|")) return host.windowFixtureInvoke(command.split("|")[1], JSON.parse(JSON.stringify(args)));
      if (command === "get_app_exit_request") return null;
      if (command === "get_startup_diagnostics") return [];
      if (command === "list_projects") return projects;
      if (command === "get_project_preparation" || command === "prepare_project") return preparations[args.projectId];
      if (command === "get_projection_invalidation_revision") return 1;
      if (command === "list_agent_sessions" || command === "get_project_service_readiness") return [];
      if (command === "get_preview_runtime_status") return { services: [], operating: false, hasStartTargets: false, configurationChanged: false, execution: null,
        previewContext: { availability: "unavailable", reason: "Simulated window test has no Preview service", diagnostic: null, services: [], projectServices: [], selection: null } };
      if (command === "get_change_summary_sync_revisions" || command === "read_empty_initiatives") return [];
      if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
      if (command === "query_change_counts") return args.queries.map((query: { stage?: string }) => {
        const count = projectProjection(args.projectId).changes.filter(item => !query.stage || item.change.stage === query.stage).length;
        return { matchedCount: count, totalCount: count };
      });
      if (command === "query_changes") {
        const items = projectProjection(args.projectId).changes.filter(item => !args.query.stage || item.change.stage === args.query.stage);
        return { items, nextCursor: null, matchedCount: items.length, totalCount: items.length, version: "fixture" };
      }
      if (command === "get_session_rail_changes") return { items: projectProjection(args.projectId).changes, sessions: [], nextCursor: null };
      if (command === "get_project_session_page") return { sessions: [], nextCursor: null };
      if (command === "get_change_verification") {
        const { attempt } = changeProjection(args.projectId, args.changeId);
        const projection = structuredClone(verificationSeed);
        projection.attempt = attempt;
        projection.evidence = projection.evidence.map(item => ({ ...item, projectId: args.projectId,
          changeId: args.changeId, attemptId: attempt?.id ?? item.attemptId }));
        return { projection, diagnostic: null };
      }
      if (command === "get_change_projection") return changeProjection(args.projectId, args.changeId);
      if (command === "probe_openspec_runtime") return { node: { available: true, supported: true, command: "/fixture/node", version: "24.0.0", minimumVersion: "22.20.0", source: "fixture", npm: null },
        executionBasis: null, nodeCandidates: [], nodeSelection: "automatic", cliAvailable: true, cliPath: "/fixture/openspec", cliVersion: "fixture" };
      return structuredClone(defaults[command] ?? null);
    });
  }, { fixture: seed, projectSeed: evidenceLongProjectProjection, changeSeed: evidenceLongChangeProjection, verificationSeed: evidenceLongVerification, locale: options.locale ?? "zh-CN" });
  return native;
}
