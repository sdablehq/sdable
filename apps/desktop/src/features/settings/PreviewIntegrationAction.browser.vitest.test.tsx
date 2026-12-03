import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { userEvent } from "vitest/browser";
import { useStore } from "zustand";
import { projectScopes } from "../../lib/desktop";
import { locales } from "../../i18n/locales";
import { ActionExecutionDialog } from "../actions/ActionExecutionDialog";
import { clearActionPresentation } from "../actions/actionPresentation";
import { PreviewRuntimePanel } from "./PreviewRuntimePanel";

vi.mock("./WorkspaceDependencyGraph", () => ({ WorkspaceDependencyGraph: ({ services, onInspect }: { services: { id: string }[]; onInspect: (value: { id: string }) => void }) => <button onClick={() => onInspect(services[0]!)}>检查集成</button> }));
vi.mock("./useStartupTest", () => ({ useStartupTest: () => ({ running: false, view: null, error: null }) }));
afterEach(async () => {
  await cleanup();
  clearActionPresentation();
  clearMocks();
});

test("设置中的明确集成提交关闭确认并按原命令展示对应 Action", async () => {
  const projectId = "integration-project";
  const scope = projectScopes.scope(projectId);
  const service = { id: "service", name: "Tauri", revision: 1, bundle: { id: "tauri", version: "1", digest: "d" }, configuration: {}, dependsOn: [] };
  const plan = { status: "changesRequired", revision: "plan-rev", checks: [], changes: [], additions: [] };
  let commandId = "";
  let release!: () => void;
  const calls: { command: string; args: Record<string, unknown> }[] = [];
  mockIPC((command, raw) => {
    const args = raw as Record<string, unknown>; calls.push({ command, args });
    if (command === "list_project_services") return [service];
    if (command === "get_project_runtime_targets" || command === "list_preview_bundles") return [];
    if (command === "inspect_tauri_preview_integration") return plan;
    if (command === "apply_tauri_preview_integration") { commandId = String(args.commandId); return new Promise(resolve => { release = () => resolve(plan); }); }
    if (command === "list_action_executions") return [{ id: "exact-integration", sourceCommandId: commandId, projectId, domain: "preview", actor: { kind: "human" }, kind: "integratePreview", title: "exact", presentation: "dialog", status: "completed", startedAtMs: 1, updatedAtMs: 2, deadlineAtMs: 3, resultSourceTurnId: null, steps: [], outputs: [], recoverable: false, revision: 1 }];
    throw new Error(`Unexpected command: ${command}`);
  });
  function Page() {
    const executions = useStore(scope.store, state => state.facts.executions);
    return <><PreviewRuntimePanel projectId={projectId} targetRefs={[]} t={locales["zh-CN"]} onChange={async () => {}} /><ActionExecutionDialog projectId={projectId} executions={executions} locale="zh-CN" onOpenDiagnostics={() => {}} /></>;
  }
  await render(<Page />);
  await vi.waitFor(() => expect([...document.querySelectorAll("button")].some(item => item.textContent === "检查集成")).toBe(true));
  await userEvent.click([...document.querySelectorAll("button")].find(item => item.textContent === "检查集成")!);
  await vi.waitFor(() => expect(document.querySelector(".bundle-integration-review")).not.toBeNull());
  await userEvent.click([...document.querySelectorAll("button")].find(item => item.textContent === locales["zh-CN"].applyPreviewIntegration)!);
  await vi.waitFor(() => expect(commandId).not.toBe(""));
  expect(document.querySelector(".bundle-integration-review")).toBeNull();
  expect(calls.find(item => item.command === "apply_tauri_preview_integration")?.args).toMatchObject({ projectId, serviceId: "service", expectedRevision: "plan-rev", confirmation: true, commandId });
  release();
  await vi.waitFor(() => expect(scope.store.getState().facts.executions.some(item => item.id === "exact-integration" && item.sourceCommandId === commandId)).toBe(true));
  await vi.waitFor(() => expect(document.querySelectorAll('[role="dialog"]').length).toBe(1));
  expect(calls.find(item => item.command === "list_action_executions")?.args).toMatchObject({ projectId, scope: { kind: "command", commandId } });
});
