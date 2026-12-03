import { render } from "vitest-browser-react/pure";
import { applicationStore } from "@desktop/state/application/applicationStore";
import {
  agentProbeFixture,
  agentConfigurationFixture,
  agentDefinitionFixture,
} from "../../../../fixtures/data/domain-data";
import type {
  AgentConnectionLayers,
  AgentConnectorUpdateState,
} from "@desktop/types/session";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import React from "react";
import { AgentConnectionsPanel } from "@desktop/features/settings/AgentConnectionsPanel";
import { ErrorNotifications } from "@desktop/components/ui/ErrorNotifications";
import { locales } from "@desktop/i18n/locales";
type Call = { command: string; args: Record<string, unknown> };
declare const window: Window &
  typeof globalThis & {
    calls: Call[];
    finishInstall: () => void;
  };
export function mountFixture(container: HTMLElement, search: string) {


window.calls = [];
const params = new URLSearchParams(search);
const locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
const t = locales[locale];
const probe = agentProbeFixture({
  id: "codex",
  name: "Codex",
  state: "ready",
  chatCapable: true,
  executablePath: "/fixture/codex",
});
const connectorCandidate: NonNullable<AgentConnectorUpdateState["candidate"]> =
  {
    definition: {
      adapter: "codex",
      package: "@agentclientprotocol/codex-acp",
      version: "1.6.0",
      entry: "node_modules/@agentclientprotocol/codex-acp/dist/index.js",
      integrity: "sha512-integrity",
      releaseNotes: "verified release notes",
      upstreamVersion: null,
      verifiedAgainst: null,
    },
    directory: {
      package: "@agentclientprotocol/codex-acp",
      version: "1.6.0",
      integrity: "sha512-integrity",
      archiveUrl: "http://localhost/catalog.tgz",
      catalogSha256: "digest",
    },
    basis: { nodeDigest: "fixture", selectedClient: null },
    confirmationToken: "confirmed-codex",
  };
let installCount = 0;
localStorage.setItem("sdable.locale", locale);
const noop = () => {};
function Fixture() {
  const [connectorReady, setConnectorReady] = React.useState(false);
  const [connectorUpdate, setConnectorUpdate] =
    React.useState<AgentConnectorUpdateState>({
      adapter: "codex",
      state: "unchecked",
      candidate: null,
      detail: null,
      checkedAt: null,
      diagnostic: null,
    });

  mockIPC(
    async (command, payload) => {
      const args = ipcArguments(payload);

      window.calls.push({ command, args });

      if (command === "get_projection_invalidation_revision")
        return 0;
      if (command === "get_agent_authentication_inventory") return [];
      if (command === "get_agent_connector_updates") return [connectorUpdate];
      if (command === "check_agent_connector_updates") {
        const next: AgentConnectorUpdateState = {
          checkedAt: null,
          diagnostic: null,
          adapter: "codex",
          state: "checked",
          candidate: params.has("no-candidate") ? null : connectorCandidate,
          detail: null,
        };
        setConnectorUpdate(next);
        return [next];
      }
      if (command === "install_agent_connector") {
        installCount++;
        if (
          stringArgument(args, "confirmationToken") !== "confirmed-codex" ||
          Object.keys(args).length !== 2
        )
          throw Error("Exact Host confirmation token required");
        if (installCount === 1) {
          setConnectorUpdate({
            checkedAt: null,
            diagnostic: null,
            adapter: "codex",
            state: "failed",
            candidate: null,
            detail: "ACP download offline",
          });
          throw {
            code: 90001,
            message: "Operation failed",
            data: { technicalDetail: "ACP download offline" },
          };
        }
        setConnectorUpdate({ ...connectorUpdate, state: "installing" });
        return new Promise((resolve) => {
          window.finishInstall = () => {
            setConnectorReady(true);
            setConnectorUpdate({
              checkedAt: null,
              diagnostic: null,
              adapter: "codex",
              state: "unchecked",
              candidate: null,
              detail: null,
            });
            resolve({
              adapter: stringArgument(args, "adapter"),
              state: "ready",
              version: "1.6.0",
            });
          };
        });
      }
      if (command === "get_agent_catalog") return applicationStore.getState().agentCatalog;
      throw Error(command);
    },
    { shouldMockEvents: true },
  );
  const layers: AgentConnectionLayers[] = [
    {
      adapter: "codex",
      connectorUpdate,
      checks: [], runtimeSelection: "codex-app", authenticationSelection: "account",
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
            id: "codex-app",
            label: "App",
            available: true,
            version: "codex-cli 0.153.4",
            detail: null,
          },
        ],
      },
      install: {
        state: connectorReady ? "ready" : "missing",
        detail: connectorReady
          ? null
          : "Managed ACP connector is not installed",
        version: connectorReady ? "1.12.0" : null,
      },
      authentication: { state: "ready", detail: null, methods: [] },
      connection: { version: null, state: "disconnected", detail: null },
      capability: { version: null, state: "unknown", detail: null },
      nextAction: connectorReady ? "connect" : "install",
      maintenance: {
        action: params.has("maintenance") ? "update" : null,
        detail: null,
      },
    },
  ];
  return (
    <main className="settings-frame__pane">
      <AgentConnectionsPanel initialAdapter="codex"
        variant={params.get("variant") === "guide" ? "guide" : "settings"}
        probes={[probe]}
        configuration={agentConfigurationFixture({
          preferredAgents: [],
          runtimeSelections: { codex: "codex-app" },
          authenticationSelections: {},
        })}
        error={null}
        definitions={[
          agentDefinitionFixture({
            adapter: "deepseek",
            name: "DeepSeek",
            mode: "configurationOnly",
            runtimeOptions: [],
            authenticationOptions: [],
            connectionProtocol: null,
          }),
          agentDefinitionFixture({
            adapter: "codex",
            name: "Codex",
            mode: "conversational",
            runtimeOptions: [
              { id: "codex-app", label: "App", runtimeContract: "fixture" },
            ],
            authenticationOptions: [],
            connectionProtocol: { kind: "acp", delivery: "managed" },
          }),
        ]}
        metadataEntries={{}}
        modelsByAdapter={{}}
        connectionStatesByAdapter={{}}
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
