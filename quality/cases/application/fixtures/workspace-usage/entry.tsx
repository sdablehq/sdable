import { render } from "vitest-browser-react/pure";
import { humanDecisionsFixture } from "../../../../fixtures/data/human-decisions";
import { sessionRealtimeSnapshot } from "../../../../fixtures/data/session-realtime";
import { changeFixture } from "../../../../fixtures/data/domain-data";
import { mockIPC } from "@tauri-apps/api/mocks";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { useState } from "react";
import "@desktop/features/projects/changeWorkspace.scss";
import { ChangeRuntimePanel } from "@desktop/features/projects/ChangeRuntimePanel";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { locales } from "@desktop/i18n/locales";
declare const window: Window &
  typeof globalThis & {
    calls: { command: string; args: InvokeArgs | undefined }[];
    mode: string;
    bytes: number;
    currentPath: string;
    finishUsage: () => void;
    opened: number;
    changeWorkspace: (next: {
      projectId: string;
      attemptId: string;
      workspacePath: string;
    }) => void;
  };
export function mountFixture(container: HTMLElement, search: string) {

const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
localStorage.setItem("sdable.locale", locale);
document.documentElement.dataset.theme = params.get("theme") ?? "light";
window.calls = [];
window.mode = "ready";
window.bytes = 3221225472;
window.currentPath = "/workspace/sdable/change-board";
mockIPC(
  async (command, args) => {
    window.calls.push({ command, args });
    if (command === "get_attempt_resource_metrics" || command === "get_attempt_preparation") return null;
    if (command === "get_change_interactions") return [];
    if (command === "get_change_human_decisions") return humanDecisionsFixture();
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ epoch: "fixture", changeId: "c" });
    if (command === "inspect_attempt_workspace_usage") {
      if (window.mode === "retiring") return null;
      const result = {
        workspacePath: window.currentPath,
        bytes: window.bytes,
        files: 175,
      };
      if (window.mode === "hold")
        return new Promise((resolve) => {
          window.finishUsage = () => resolve(result);
        });
      if (window.mode === "fail")
        throw {
          code: 40133,
          message: "Could not read workspace usage.",
          data: {
            errorId: "usage-read",
            sources: [
              { message: "Permission denied while reading the workspace" },
            ],
          },
        };
      return result;
    }
    throw Error(command);
  },
  { shouldMockEvents: true },
);
function App() {
  const [identity, setIdentity] = useState({
    projectId: "p",
    attemptId: "a",
    workspacePath: window.currentPath,
  });
  window.changeWorkspace = (next) => {
    window.currentPath = next.workspacePath;
    setIdentity((value) => ({ ...value, ...next }));
  };
  return (
    <main className="change-detail-panels">
      <ErrorNotifications>
        <ChangeRuntimePanel
          change={changeFixture({
            id: "c",
            projectId: identity.projectId,
            stage: "Running",
            attemptId: identity.attemptId,
          })}
          services={[]}
          workspacePath={identity.workspacePath}
          revealingWorkspace={false}
          onOpenWorkspace={() => {
            window.opened = (window.opened ?? 0) + 1;
          }}
          locale={locale}
          t={locales[locale]}
        />
      </ErrorNotifications>
    </main>
  );
}
return render(<App />, { container });
}
