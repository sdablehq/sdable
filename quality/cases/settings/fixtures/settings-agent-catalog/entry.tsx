import { render } from "vitest-browser-react/pure";
import { isRecord } from "../../../../contracts/value";
import { agentProbeFixture, agentDefinitionFixture } from "../../../../fixtures/data/domain-data";
import type {
  AgentConnectionLayers,
  AgentConfiguration,
} from "@desktop/types/session";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import React from "react";
import { AgentConnectionsPanel } from "@desktop/features/settings/AgentConnectionsPanel";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { locales } from "@desktop/i18n/locales";
type Call = { command: string; args: Record<string, unknown> };
declare const window: Window &
  typeof globalThis & { calls: Call[]; rejectSave: boolean };
export function mountFixture(container: HTMLElement, search: string) {


window.calls = [];
window.rejectSave = false;
const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
const t = locales[locale];
localStorage.setItem("sdable.locale", locale);
const noop = () => {};
function Fixture() {
  const [configuration, setConfiguration] = React.useState<AgentConfiguration>({
    revision: "fixture-0",
    customAgents: [],
    preferredAgents: [],
    runtimeSelections: { codex: "system" },
    authenticationSelections: {},
  });

  mockIPC(
    async (command, payload) => {
      const args = ipcArguments(payload);

      window.calls.push({ command, args });
      if (command === "get_agent_authentication_inventory") return [];
      if (command === "get_agent_connector_status")
        return { adapter: stringArgument(args, "adapter"), state: "ready" };
      if (command === "set_custom_agents") {
        if (window.rejectSave) throw new Error("Custom Agent save failed");
        if (args.expectedRevision !== configuration.revision)
          throw new Error("stale configuration revision");
        const customAgents = args.customAgents;
        if (
          !Array.isArray(customAgents) ||
          !customAgents.every(
            (
              value: unknown,
            ): value is AgentConfiguration["customAgents"][number] =>
              isRecord(value) &&
              typeof value.id === "string" &&
              typeof value.name === "string" &&
              typeof value.program === "string" &&
              Array.isArray(value.args) &&
              value.args.every((arg: unknown) => typeof arg === "string") &&
              isRecord(value.env) &&
              Object.values(value.env).every((env) => typeof env === "string"),
          )
        )
          throw Error("Invalid customAgents fixture");
        const next = {
          ...configuration,
          revision:
            "fixture-" +
            (Number(configuration.revision!.split("-").at(-1)) + 1),
          customAgents,
        };
        setConfiguration(next);
        return next;
      }
      return null;
    },
    { shouldMockEvents: true },
  );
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
      install: { state: "ready", detail: null, version: "1.12.0" },
      authentication: { state: "ready", detail: null, methods: [] },
      connection: { version: null, state: "connected", detail: null },
      capability: { version: null, state: "ready", detail: null },
      nextAction: "connect",
      maintenance: { action: null, detail: null },
    },
  ];
  return (
    <main className="settings-frame__pane">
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
        configuration={configuration}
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
        customAgents={configuration.customAgents}
        metadataEntries={{}}
        modelsByAdapter={{}}
        connectionStatesByAdapter={{ codex: "connected" }}
        connectionDetailsByAdapter={{}}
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
    </main>
  );
}
return render(<ErrorNotifications>
    <Fixture />
  </ErrorNotifications>, { container });
}
