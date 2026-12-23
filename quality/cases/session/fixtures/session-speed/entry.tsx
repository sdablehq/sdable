import { windowGeometry } from "../../../../fixtures/tauri/window-geometry";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments } from "../../../../fixtures/tauri/browser-ipc";
import {
  agentModelFixture,
  agentConfigurationFixture,
  agentProbeFixture,
  agentMetadataEntryFixture,
} from "../../../../fixtures/data/domain-data";

import type { InvokeArgs } from "@tauri-apps/api/core";
declare const window: Window &
  typeof globalThis & {
    calls: InvokeArgs[];
    __TAURI_INTERNALS__: {
      invoke: (command: string, args: InvokeArgs) => Promise<unknown>;
    };
  };

import { createRoot } from "react-dom/client";
import App from "@desktop/App";
import { intentFixture } from "../../../../fixtures/data/intent";
import { installScenarioStubIfRequested } from "@desktop/lib/scenarioPreview";
installScenarioStubIfRequested();
const internals = window.__TAURI_INTERNALS__;
const invoke = internals.invoke;
const standard = new URLSearchParams(location.search).has("standard");
const model = agentModelFixture({
  id: "model",
  name: "Model",
  isDefault: true,
  inputModalities: ["text"], imageInput: { accepted: false, reason: null },
  supportedReasoningEfforts: ["low", "high"],
  defaultReasoningEffort: "low",
  supportedServiceTiers: ["fast"],
  defaultServiceTier: "fast",
});
const configuration = agentConfigurationFixture({
  runtimeSelections: {},
  authenticationSelections: {},
  customAgents: [],
});
const intents = intentFixture({
  agent: "codex",
  model: "model",
  reasoningEffort: "high",
  serviceTier: standard ? null : "fast",
  managedExecutionPermission: "requestApproval",
});
window.calls = [];

mockIPC(
  async (command, payload) => {
    if (command.startsWith("plugin:window|")) return windowGeometry(command, payload);
    const args = ipcArguments(payload);
    if (command === "get_agent_configuration")
      return structuredClone(configuration);
    if (command === "get_agent_intents") return structuredClone(intents);
    if (command === "get_agent_authentication_statuses") return [];
    if (command === "get_agent_catalog")
      return {
        entries: {
          codex: agentMetadataEntryFixture({
            adapter: "codex",
            runtimeFingerprint:
              intents.resolutions.discuss.selection!.runtimeFingerprint,
            models: [model],
            probe: agentProbeFixture({
              id: "codex",
              name: "Codex",
              state: "ready",
              chatCapable: true,
            }),
          }),
        },
        definitions: [],
        permissionModes: {
          codex: ["requestApproval", "approveForMe", "fullAccess"],
        },
        initializationStates: { codex: "ready" },
        modelDiscovery: { codex: { state: "ready", detail: null } },
        conversationAvailable: { codex: true },
        connectionStates: { codex: "connected" },
        connectionDetails: {},
      };
    if (command === "start_and_send_agent_message") {
      window.calls.push(structuredClone(args));
      return new Promise(() => {});
    }
    return invoke(command, args);
  },
  { shouldMockEvents: true },
);
createRoot(document.getElementById("root")!).render(<App />);
