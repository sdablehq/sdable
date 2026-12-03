import { render } from "vitest-browser-react/pure";
import type { AttemptServiceBinding } from "@desktop/types/runtime";
import { changeFixture, agentTurnFixture, changeRuntimeFixture } from "../../../../fixtures/data/domain-data";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { AppResponse } from "@desktop/types/errors";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { ErrorProjection } from "@desktop/components/ui/ErrorProjection";
import { ErrorProjectionList } from "@desktop/components/ui/ErrorProjectionList";
import { useChangeProjection } from "@desktop/features/projects/useChangeProjection";
import { WorkspaceUsage } from "@desktop/features/projects/WorkspaceUsage";
import { ExecutionLogs } from "@desktop/features/projects/ExecutionLogs";
import { PlanConfirmationCard } from "@desktop/features/chat/PlanConfirmationCard";
import { ChatTurnCapabilities } from "@desktop/features/chat/ChatTurnCapabilities";
import { useStartupDiagnostics } from "@desktop/features/projects/useStartupDiagnostics";
import { ProjectLibrary } from "@desktop/features/projects/ProjectLibrary";
import { WorkspacePreparationPanel } from "@desktop/features/settings/WorkspacePreparationPanel";
import { locales } from "@desktop/i18n/locales";
declare const window: Window &
  typeof globalThis & {
    failure: AppResponse;
    repeatErrors: AppResponse[];
    failing: boolean;
  };
export function mountFixture(container: HTMLElement) {

window.failure = {
  code: 30001,
  message: "The source operation failed",
  data: {
    errorId: "95b8fe9b-958e-41a0-972e-37dc516102d4",
    context: { source: "native-command" },
    sources: [
      {
        code: "SOURCE_IO",
        message: "Underlying resource disappeared",
        data: { errorId: "880d493c-b1f0-4a46-9f23-653042bf4f2c" },
      },
    ],
    runtimeDiagnostics: {
      errorId: "runtime-only-root-id",
      name: "Error",
      message: "Worker stopped",
      causes: [
        {
          name: "Error",
          message: "Original Node IO failure",
          code: "PREVIEW_RUNTIME_DIAGNOSTIC_PROTOCOL_FAILURE",
          data: { errorId: "31fd0047-cd2e-4f50-90c2-d4651dedc16e" },
        },
      ],
      handlingErrors: [
        {
          name: "Error",
          message: "Cleanup failed",
          code: 70002,
          data: {
            errorId: "f13ddabb-3942-4677-a482-3f493a8d81ba",
            token: "abc123456789",
            sources: [
              {
                code: "CORE_CLEANUP_SOURCE_FAILURE_CODE",
                message: "cleanup source cause",
              },
            ],
            runtimeDiagnostics: {
              causes: [
                {
                  code: "CORE_NESTED_RUNTIME_CAUSE_CODE",
                  message: "nested runtime cause",
                },
              ],
              handlingErrors: [
                {
                  code: "CORE_NESTED_RUNTIME_CLEANUP_FAILURE_CODE",
                  message: "nested runtime cleanup failure",
                },
              ],
            },
            handlingErrors: [{ code: 70003, message: "Nested cleanup failed" }],
          },
        },
      ],
    },
  },
};
window.repeatErrors = [
  {
    code: 30001,
    message: "Repeated failure",
    data: { errorId: "repeat-1", detail: "first" },
  },
  {
    code: 30001,
    message: "Repeated observation",
    data: { errorId: "repeat-1", detail: "second" },
  },
  { code: 30001, message: "Repeated failure", data: { errorId: "repeat-2" } },
  { code: 30001, message: "Repeated failure", data: { detail: "without source identity" } },
];
window.failing = true;
mockIPC(
  async (command) => {
    if (command === "get_startup_diagnostics")
      return [
        {
          id: "startup:test",
          code: 70043,
          scenario: "startup.load",
          component: "projectRegistry",
          summary: "Startup registry failed",
          technicalDetail: "Registry read diagnostic",
          data: {
            context: { source: "startup-loader" },
            sources: [
              { code: "REGISTRY_IO", message: "Original registry read failed" },
            ],
          },
        },
      ];
    if (window.failing) throw structuredClone(window.failure);
    if (command === "get_change_projection") {
      const detail = { ...changeRuntimeFixture({ state: { stage: "draft", activity: "editable" } }),
        change: changeFixture({ id: "change", projectId: "project", stage: "Draft" }) };
      return detail;
    }
    if (command === "get_workspace_preparation")
      return { command: "", runs: [] };
    if (command === "inspect_attempt_workspace_usage")
      return { workspacePath: "/workspace", bytes: 0, files: 0 };
    if (command === "read_attempt_service_logs") return [];
    throw new Error(command);
  },
  { shouldMockEvents: true },
);
function Projection() {
  const read = useChangeProjection("project", "change", 1, 0);
  return (
    <section data-testid="change-read">
      {read.error && <ErrorProjection error={read.error} />}
      <button onClick={read.retry}>Retry change read</button>
    </section>
  );
}
function Startup() {
  const diagnostics = useStartupDiagnostics(true, "Could not load diagnostics");
  return (
    <ProjectLibrary
      projects={[]}
      loading={false}
      addDisabled={true}
      t={locales["en-US"]}
      startupDiagnostics={diagnostics}
      onAddProject={() => {}}
      onSelectProject={() => {}}
      onRemoveProject={() => {}}
    />
  );
}
const binding: AttemptServiceBinding = {
  runtimeRevision: 1,
  runtimeBasisDigest: "basis",
  runtimeInstanceName: "fixture",
  worktreePath: "/workspace",
  state: "ready",
  observations: [],
  projectId: "project",
  changeId: "change",
  attemptId: "attempt",
  serviceId: "web",
};
const readImage = () =>
  window.failing
    ? Promise.reject(structuredClone(window.failure))
    : Promise.resolve("data:image/png;base64,AQID");
return render(<ErrorNotifications>
    <Projection />
    <section data-testid="shared-en">
      {<ErrorProjection error={window.failure} locale="en-US" />}
    </section>
    <section data-testid="shared-zh">
      {<ErrorProjection error={window.failure} locale="zh-CN" />}
    </section>
    <section data-testid="occurrences">
      <ErrorProjectionList errors={window.repeatErrors} locale="en-US" />
    </section>
    <div data-testid="workspace-usage">
      <WorkspaceUsage
        projectId="project"
        attemptId="attempt"
        workspacePath="/workspace"
        locale="en-US"
      />
    </div>
    <div data-testid="logs">
      <ExecutionLogs services={[binding]} locale="en-US" />
    </div>
    <div data-testid="plan">
      <PlanConfirmationCard identity="fixture:structured-errors:proposal"
        locale="en-US"
        onSubmit={async () => {
          if (window.failing) throw structuredClone(window.failure);
        }}
      />
    </div>
    <div data-testid="capture">
      <ChatTurnCapabilities
        turn={agentTurnFixture({
          id: "turn",
          sessionId: "session",
          eventId: "event",
          status: "running",
          phase: "streaming",
        })}
        sessionId="session"
        change={changeFixture({
          id: "change",
          projectId: "project",
          stage: "Running",
        })}
        captures={[
          {
            projectId: "project",
            changeId: "change",
            attemptId: "attempt",
            sourceServiceId: "web",
            capture: {
              id: "capture",
              sourceTurnId: "turn",
              requirementKeys: [],
              route: "/",
              filePath: "/capture.png",
              createdAtMs: 1,
            },
          },
        ]}
        locale="en-US"
        onOpen={() => {}}
        readImage={readImage}
      />
    </div>
    <div data-testid="startup">
      <Startup />
    </div>
    <div data-testid="workspace-preparation">
      <WorkspacePreparationPanel projectId="project" t={locales["en-US"]} />
    </div>
  </ErrorNotifications>, { container });
}
