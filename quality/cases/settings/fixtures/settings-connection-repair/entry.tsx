import { render } from "vitest-browser-react/pure";
import {
  agentProbeFixture,
  agentConfigurationFixture,
  agentDefinitionFixture,
} from "../../../../fixtures/data/domain-data";
import type { AgentConnectionLayers } from "@desktop/types/session";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import { AgentConnectionsPanel } from "@desktop/features/settings/AgentConnectionsPanel";
import { locales } from "@desktop/i18n/locales";
type Call = { command: string; args: Record<string, unknown> };
declare const window: Window & typeof globalThis & { calls: Call[] };
export function mountFixture(container: HTMLElement, search: string) {


const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
const t = locales[locale];
const installState =
  params.get("install") === "ready" ? "ready" : "repairRequired";
const layers: AgentConnectionLayers[] = [
  {
    adapter: "codex",
    checks: [], runtimeSelection: "system", authenticationSelection: "account",
    node: {
      state: "ready",
      version: "v22.20.0",
      detail: null,
    },
    availability: {
      repair: null,
      state: "available",
      detail: null,
      options: [
        {
          id: "system",
          label: "CLI",
          available: true,
          version: "codex-cli 0.153.4",
          detail: null,
        },
      ],
    },
    install: {
      state: installState,
      detail:
        "The installed connection component has no verified artifact record; install it again",
      version: installState === "ready" ? "1.12.0" : null,
    },
    authentication: { state: "ready", detail: null, methods: [] },
    connection: {
      version: null,
      state: "failed",
      detail:
        "codex is not connected because its connection component is not installed; install it in Settings → Agent connections, then connect",
    },
    capability: { version: null, state: "ready", detail: null },
    nextAction: installState === "ready" ? "connect" : "repair",
    maintenance: {
      action: installState === "ready" ? "refreshUpdate" : null,
      detail: null,
    },
  },
];
const noop = () => {};
window.calls = [];
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);

    window.calls.push({ command, args });
    if (command === "get_agent_authentication_inventory") return [];
    if (command === "get_agent_connector_status")
      return {
        adapter: stringArgument(args, "adapter"),
        state: installState,
        version: installState === "ready" ? "1.12.0" : null,
        detail: null,
      };
    return null;
  },
  { shouldMockEvents: true },
);
return render(<main className="settings-frame__pane">
    <AgentConnectionsPanel
      probes={[
        agentProbeFixture({
          id: "codex",
          name: "Codex",
          state: "ready",
          chatCapable: true,
          executablePath: "/fixture/codex",
        }),
      ]}
      configuration={agentConfigurationFixture({
        preferredAgents: [],
        runtimeSelections: { codex: "system" },
        authenticationSelections: {},
      })}
      error={null}
      definitions={[
        agentDefinitionFixture({
          adapter: "codex",
          name: "Codex",
          mode: "conversational",
          runtimeOptions: [
            { id: "system", label: "CLI", runtimeContract: "fixture" },
          ],
          authenticationOptions: [],
          connectionProtocol: { kind: "acp", delivery: "managed" },
        }),
      ]}
      metadataEntries={{}}
      modelsByAdapter={{}}
      connectionStatesByAdapter={{ codex: "failed" }}
      connectionDetailsByAdapter={{
        codex:
          "codex is not connected because its connection component is not installed; install it in Settings → Agent connections, then connect",
      }}
      connectionLayers={layers}
      onConnect={noop}
      onRunLogin={async () => null}
      onOpenAuthConfiguration={noop}
      onSaveApiKey={async () => false}
      onRemoveApiKey={async () => false}
      onAuthenticationChange={noop}
      onUseSystem={noop}
      onUseCodexApp={noop}
      onPreferredAgentsChange={noop}
      t={t}
    />
  </main>, { container });
}
