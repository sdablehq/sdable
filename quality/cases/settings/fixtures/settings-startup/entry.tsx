import { render } from "vitest-browser-react/pure";
import type { OpenSpecRuntimeStatus } from "@desktop/types/semantics";
import type { InvokeArgs } from "@tauri-apps/api/core";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState, useRef, StrictMode } from "react";
import { vi } from "vitest";
import { startupRuntime, createStartupRuntime } from "@desktop/lib/startupRuntime";
import { useStartupRuntime } from "@desktop/features/settings/useStartupRuntime";
import { NodeRuntimePanel } from "@desktop/features/settings/NodeRuntimePanel";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { locales } from "@desktop/i18n/locales";
import { useApplicationStore } from "@desktop/state/application/useApplicationStore";
import { applicationStore, publishApplicationRuntime, publishRuntimeFeedback } from "@desktop/state/application/applicationStore";
declare const window: Window &
  typeof globalThis & {
    folderCalls: { command: string; args: InvokeArgs | undefined }[];
    folderFails: boolean;
    calls: number;
    finish: () => void;
    fail: () => void;
  };
export function mountFixture(container: HTMLElement) {
localStorage.setItem("sdable.locale", "en-US");

applicationStore.setState(applicationStore.getInitialState(), true);
const runtime = createStartupRuntime();
vi.spyOn(startupRuntime, "start").mockImplementation(runtime.start);
vi.spyOn(startupRuntime, "subscribe").mockImplementation(runtime.subscribe);
window.folderFails = false;
const node = (command: string): OpenSpecRuntimeStatus["node"] => ({
  available: true,
  supported: true,
  command,
  version: "v22.20.0",
  minimumVersion: "22.20.0",
  source: "selected",
  npm: { command: command.replace(/node$/, "npm"), version: "11.5.0" },
});
const snapshot = (command: string): OpenSpecRuntimeStatus => ({
  checks: [],
  executionBasis: null,
  cliAvailable: true,
  cliPath: "/fixture/openspec",
  node: node(command),
  nodeCandidates: [node(command), { ...node("/other/node"), version: null, npm: null }],
  nodeSelection: "selected",
  cliVersion: "1.0",
});
window.folderCalls = [];
mockIPC(
  async (command, args) => {
    window.folderCalls.push({ command, args });
    if (window.folderFails) throw { code: 30001, message: "folder unavailable", data: {} };
  },
  { shouldMockEvents: true },
);
window.calls = 0;
startupRuntime.start(() => {
  window.calls++;
  return new Promise((resolve, reject) => {
    window.finish = () => resolve(snapshot("/saved/node"));
    window.fail = () => reject({ code: 30001, message: "startup offline", data: {} });
  });
});
function Fixture() {
  const runtime = useApplicationStore(data => data.runtime);
  const refreshing = useApplicationStore(data => data.runtimeRefreshing);
  const error = useApplicationStore(data => data.runtimeSettingsError);
  const revision = useRef(0);
  const [visible, setVisible] = useState(true);
  useStartupRuntime({
    desktop: true,
    runtimeRequestRevision: revision,
    unknownError: "Unknown",
  });
  const choose = () => {
    revision.current++;
    publishApplicationRuntime(snapshot("/new/node"));
    publishRuntimeFeedback({ refreshing: false });
  };
  return (
    <>
      <button onClick={() => setVisible(!visible)}>Toggle settings</button>
      <button onClick={choose}>New selection</button>
      {visible && (
        <NodeRuntimePanel
          runtime={runtime}
          refreshing={refreshing}
          busy={false}
          error={error}
          onRefresh={choose}
          onSelect={choose}
          onChoose={choose}
          t={locales["en-US"]}
        />
      )}
    </>
  );
}
return render(<StrictMode>
    <ErrorNotifications>
      <Fixture />
    </ErrorNotifications>
  </StrictMode>, { container });
}
