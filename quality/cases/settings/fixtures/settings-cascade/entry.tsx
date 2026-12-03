import { render } from "vitest-browser-react/pure";
import {
  agentProbeFixture,
  agentConfigurationFixture,
  agentDefinitionFixture,
  agentModelFixture,
} from "../../../../fixtures/data/domain-data";
import type { AgentConnectionLayers } from "@desktop/types/session";
import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import { useState } from "react";
import { AgentConnectionsPanel } from "@desktop/features/settings/AgentConnectionsPanel";
import { NodeRuntimePanel } from "@desktop/features/settings/NodeRuntimePanel";
import { locales } from "@desktop/i18n/locales";
type Call = { command: string; args: Record<string, unknown> };
declare const window: Window &
  typeof globalThis & {
    calls: Call[];
    failSave: boolean;
    requireLogin: () => void;
    lockConfiguration: () => void;
  };
export function mountFixture(container: HTMLElement) {


const t = locales["en-US"],
  ids = ["claude", "codex", "opencode", "cursor"] as const;
window.calls = [];
window.failSave = false;
mockIPC(
  async (command, payload) => {
    const args = ipcArguments(payload);

    window.calls.push({ command, args });
    if (command === "get_agent_authentication_inventory")
      return [
        {
          authenticationId: "account",
          state: "ready",
          account: "Local account",
          detail: null,
        },
        {
          authenticationId: "api-key",
          state: "missing",
          account: null,
          detail: null,
        },
      ];
    if (command === "get_agent_connector_status")
      return { adapter: stringArgument(args, "adapter"), state: "ready" };
    return null;
  },
  { shouldMockEvents: true },
);
const node = {
  minimumVersion: "22.20.0",
  available: true,
  supported: true,
  command: "/fixture/node",
  version: "22.20.0",
  source: "selected",
  npm: { command: "/fixture/npm", version: "11.5.0" },
};
const noop = () => {};
const layers: AgentConnectionLayers[] = ids.map((id) => ({
  adapter: id,
  checks: [], runtimeSelection: "system", authenticationSelection: "account",
  node: {
    state: "ready",
    version: "22.20.0",
    required: "22.20.0",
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
        version: "1.0.0",
        detail: null,
      },
      ...(id === "codex"
        ? [
            {
              id: "codex-app",
              label: "App",
              available: true,
              version: "1.0.0",
              detail: null,
            },
          ]
        : []),
    ],
  },
  install: { state: "notRequired", detail: null, version: null },
  authentication: {
    state: "ready",
    detail: null,
    methods: [],
    options: [
      {
        authenticationId: "account",
        state: "ready",
        account: "Local account",
        detail: null,
      },
      {
        authenticationId: "api-key",
        state: "missing",
        account: null,
        detail: null,
      },
    ],
  },
  connection: { version: null, state: "connected", detail: null },
  capability: { version: null, state: "ready", detail: null },
  nextAction: "none",
  maintenance: { action: null, detail: null },
}));
function Fixture() {
  const [projection, setProjection] = useState(layers),
    [runtimes, setRuntimes] = useState({}),
    [preferred, setPreferred] = useState<string[]>([]),
    [auth, setAuth] = useState({ codex: "account" }),
    [error, setError] = useState<string | null>(null);
  const authentication = (state: "ready" | "missing") =>
    setProjection((current) =>
      current.map((layer) => ({
        ...layer,
        authentication: {
          ...layer.authentication,
          state,
          options: (layer.authentication.options ?? []).map((option) =>
            option.authenticationId === "account"
              ? { ...option, state }
              : option,
          ),
        },
        connection: { version: null, state: "disconnected", detail: null },
        nextAction: state === "ready" ? "connect" : "authenticate",
      })),
    );
  window.requireLogin = () => authentication("missing");
  window.lockConfiguration = () =>
    setProjection((current) =>
      current.map((layer) => ({ ...layer, configurationLocked: true })),
    );
  const change = (id: string, kind: string, next: string) => {
    window.calls.push({ command: kind, args: { id, next } });
    if (kind === "authentication")
      setAuth((current) => ({ ...current, [id]: next }));
    else setRuntimes((current) => ({ ...current, [id]: next }));
    setProjection((current) =>
      current.map((layer) =>
        layer.adapter === id
          ? {
              ...layer,
              connection: {
                version: null,
                state: "disconnected",
                detail: null,
              },
            }
          : layer,
      ),
    );
  };
  return (
    <main className="settings-frame__pane">
      <AgentConnectionsPanel
        probes={ids.map((id) =>
          agentProbeFixture({ id, state: "ready", chatCapable: true }),
        )}
        configuration={agentConfigurationFixture({
          preferredAgents: preferred,
          authenticationSelections: auth,
          runtimeSelections: runtimes,
        })}
        error={error}
        metadataEntries={{}}
        connectionStatesByAdapter={Object.fromEntries(
          projection.map((layer) => [
            layer.adapter,
            layer.connection.state === "connected"
              ? "connected"
              : "disconnected",
          ]),
        )}
        connectionDetailsByAdapter={{}}
        connectionLayers={projection}
        definitions={[
          ...ids.map((adapter) =>
            agentDefinitionFixture({
              adapter,
              name: {
                claude: "Claude Code",
                codex: "Codex",
                opencode: "OpenCode",
                cursor: "Cursor",
              }[adapter],
              mode: "conversational",
              steering: "unverified",
              runtimeOptions:
                adapter === "codex"
                  ? [
                      {
                        id: "system",
                        label: "CLI",
                        runtimeContract: "fixture",
                      },
                      {
                        id: "codex-app",
                        label: "App",
                        runtimeContract: "fixture",
                      },
                    ]
                  : [
                      {
                        id: "system",
                        label: "CLI",
                        runtimeContract: "fixture",
                      },
                    ],
              authenticationOptions:
                adapter === "opencode"
                  ? [
                      {
                        id: "provider",
                        label: "Provider credentials",
                        credentialKind: "providerCredentials",
                        interaction: "providerConfiguration",
                      },
                    ]
                  : [
                      {
                        id: "account",
                        label: "Provider native Account authentication",
                        credentialKind: "account",
                        interaction: "login",
                      },
                      {
                        id: "api-key",
                        label: "API Key",
                        credentialKind: "apiKey",
                        interaction: "secretEditor",
                      },
                    ],
              connectionProtocol: null,
            }),
          ),
          agentDefinitionFixture({
            adapter: "deepseek",
            name: "DeepSeek",
            mode: "configurationOnly",
            runtimeOptions: [],
            authenticationOptions: [],
          }),
          agentDefinitionFixture({
            adapter: "pi",
            name: "Pi",
            mode: "configurationOnly",
            runtimeOptions: [],
            authenticationOptions: [],
          }),
        ]}
        modelsByAdapter={{
          codex: [
            agentModelFixture({
              id: "long-model",
              name: "An intentionally very long model name that should not widen controls",
              supportedReasoningEfforts: ["high"],
              inputModalities: ["text"], imageInput: { accepted: false, reason: null },
            }),
          ],
        }}
        onConnect={noop}
        onRunLogin={async () => {
          authentication("ready");
          return {
            authenticationId: "account",
            state: "ready",
            account: null,
            detail: null,
          };
        }}
        onOpenAuthConfiguration={noop}
        onUseSystem={(id) => change(id, "runtime", "system")}
        onUseCodexApp={() => change("codex", "runtime", "codex-app")}
        onAuthenticationChange={(id, next) =>
          change(id, "authentication", next)
        }
        onPreferredAgentsChange={setPreferred}
        onRemoveApiKey={async () => true}
        onSaveApiKey={async () => {
          if (window.failSave) {
            setError("credential save failed");
            return false;
          }
          setError(null);
          setProjection((current) =>
            current.map((layer) => ({
              ...layer,
              authentication: {
                ...layer.authentication,
                options: (layer.authentication.options ?? []).map((option) =>
                  option.authenticationId === "api-key"
                    ? { ...option, state: "ready" }
                    : option,
                ),
              },
            })),
          );
          return true;
        }}
        t={t}
      />
      <NodeRuntimePanel
        runtime={{
          checks: [],
          executionBasis: null,
          cliAvailable: true,
          cliPath: "/fixture/openspec",
          node,
          nodeCandidates: [node],
          nodeSelection: "selected",
          cliVersion: "2.1.1",
        }}
        refreshing={false}
        busy={false}
        error={null}
        onRefresh={noop}
        onSelect={noop}
        onChoose={noop}
        t={t}
      />
    </main>
  );
}
return render(<Fixture />, { container });
}
