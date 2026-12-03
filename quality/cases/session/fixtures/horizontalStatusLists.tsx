import { mockIPC } from "@tauri-apps/api/mocks";
import { render, type RenderResult } from "vitest-browser-react/pure";
import { CheckList } from "../../../../apps/desktop/src/components/ui/CheckList";
import {
  StatusList,
  StatusListItem,
  type StatusListEntry,
} from "../../../../apps/desktop/src/components/ui/StatusList";
import { AgentConnectionsPanel } from "../../../../apps/desktop/src/features/settings/AgentConnectionsPanel";
import { ErrorNotifications } from "../../../../apps/desktop/src/components/ui/ErrorNotifications";
import {
  locales,
  type Locale,
} from "../../../../apps/desktop/src/i18n/locales";
import type {
  CheckItem,
  CheckReason,
} from "../../../../apps/desktop/src/types/checks";
import type {
  AgentConnectionLayers,
  AgentConnectionState,
  AgentIntegrationDefinition,
  AgentMetadataCache,
} from "../../../../apps/desktop/src/types/session";
import "../../../../apps/desktop/src/styles/app.scss";
import "../../../../apps/desktop/src/styles/button-surfaces.scss";
import "../../../../apps/desktop/src/styles/edit-decision-group.scss";
import { applicationStore } from "../../../../apps/desktop/src/state/application/applicationStore";
type AgentState =
  "login" | "ready" | "connecting" | "failed" | "connected" | "installing";
export type StatusListFixtureApi = {
  setChecksPassed: () => void;
  setAgent: (state: AgentState) => void;
  calls: Array<{ command: string; args?: unknown }>;
};
export async function mountFixture(container: HTMLElement, search: string) {
  const params = new URLSearchParams(search);
  const locale: Locale = params.get("locale") === "en-US" ? "en-US" : "zh-CN";
  const t = locales[locale];
  const zh = locale === "zh-CN";
  document.documentElement.lang = locale;
  document.documentElement.dataset.theme = params.get("theme") ?? "light";
  let checksPassed = false;
  let agentState: AgentState = "login";
  const calls: StatusListFixtureApi["calls"] = [];
  let root: RenderResult | undefined;
  const labels = zh
    ? ["准备环境", "启动服务", "检查就绪", "完成清理"]
    : ["Prepare", "Start service", "Readiness", "Cleanup"];
  const reasons = zh
    ? {
        login: "需要完成登录后才能连接。",
        dependency: "等待登录完成。",
        failure: "连接初始化失败，请检查当前 Agent 后重试。",
        running: "正在启动服务，等待进程响应。",
        complete: "清理已完成。",
      }
    : {
        login: "Sign in before connecting.",
        dependency: "Waiting for sign-in.",
        failure:
          "Connection initialization failed. Check the current Agent and retry.",
        running: "Starting the service and waiting for its response.",
        complete: "Cleanup complete.",
      };
  const reason = (message: string): CheckReason => ({
    code: "fixture.reason",
    message,
    details: [],
  });
  const passed = (id: string, title: string): CheckItem => ({
    id,
    title,
    state: { status: "settled", conclusion: { kind: "passed" } },
  });
  const blocked = (id: string, title: string, message: string): CheckItem => ({
    id,
    title,
    state: {
      status: "settled",
      conclusion: { kind: "blocked", reason: reason(message) },
    },
  });
  const pending = (
    id: string,
    title: string,
    message = reasons.dependency,
    dependencies = ["authentication"],
  ): CheckItem => ({
    id,
    title,
    state: { status: "notRun", reason: reason(message), dependencies },
  });
  const failed = (id: string, title: string): CheckItem => ({
    id,
    title,
    state: {
      status: "settled",
      conclusion: {
        kind: "failed",
        error: {
          code: 70043,
          message: reasons.failure,
          data: {
            errorId: "fixture-connection",
            context: { source: "horizontal-fixture" },
          },
        },
      },
    },
  });
  function progressItems(): StatusListEntry[] {
    return labels.map((title, index) => {
      const status =
        index === 0 ? "success" : index === 1 ? "running" : "pending";
      return {
        id: String(index),
        title,
        status,
        connectsFromPrevious: index > 0,
        statusLabel:
          status === "success"
            ? t.statusCheckPassed
            : status === "pending"
              ? t.statusCheckPending
              : t.statusCheckRunning,
      };
    });
  }
  function checks(): CheckItem[] {
    const entries = [
      passed("node", "Node.js"),
      passed("availability", t.agentStepAvailable),
      passed("install", t.agentStepInstall),
      blocked("authentication", t.agentAuthentication, reasons.login),
      pending("connection", t.agentStepConnection),
      failed("capability", t.agentCheckCapability),
    ];
    return checksPassed
      ? entries.map((item) => passed(item.id, item.title))
      : entries;
  }
  function agentLayers(): AgentConnectionLayers {
    const login = agentState === "login";
    const connected = agentState === "connected";
    const connecting = agentState === "connecting";
    const installing = agentState === "installing";
    const connectionState: AgentConnectionState = connected
      ? "connected"
      : connecting
        ? "connecting"
        : agentState === "failed"
          ? "failed"
          : "disconnected";
    return {
      adapter: "codex",
      runtimeSelection: "codex-cli",
      authenticationSelection: "account",
      node: { state: "ready", version: "24.15.0", detail: null },
      availability: {
        state: "available",
        repair: null,
        detail: null,
        options: [
          {
            id: "codex-cli",
            label: "CLI",
            available: true,
            version: "0.153.4",
            detail: null,
          },
        ],
      },
      install: {
        state: installing ? "missing" : "ready",
        version: installing ? null : "1.12.0",
        detail: null,
      },
      authentication: {
        state: login ? "missing" : "ready",
        detail: null,
        methods: [],
      },
      connection: { state: connectionState, detail: null, version: null },
      capability: {
        state: connected ? "ready" : "incomplete",
        detail: null,
        version: null,
      },
      nextAction: installing
        ? "install"
        : login
          ? "authenticate"
          : connected || connecting
            ? "none"
            : "connect",
      maintenance: { action: null, detail: null },
      connectorUpdate: {
        adapter: "codex",
        state: installing ? "installing" : "unchecked",
        checkedAt: null,
        candidate: null,
        detail: null,
        diagnostic: null,
      },
      checks: [
        passed("node", "Node.js"),
        passed("availability", t.agentStepAvailable),
        installing
          ? {
              id: "install",
              title: t.agentStepInstall,
              state: { status: "running" },
            }
          : passed("install", t.agentStepInstall),
        login
          ? blocked("authentication", t.agentAuthentication, reasons.login)
          : passed("authentication", t.agentAuthentication),
        connected
          ? passed("connection", t.agentStepConnection)
          : connecting
            ? {
                id: "connection",
                title: t.agentStepConnection,
                state: { status: "running" },
              }
            : agentState === "failed"
              ? failed("connection", t.agentStepConnection)
              : login
                ? pending("connection", t.agentStepConnection)
                : pending(
                    "connection",
                    t.agentStepConnection,
                    installing
                      ? zh
                        ? "等待安装完成。"
                        : "Waiting for installation."
                      : zh
                        ? "尚未建立连接。"
                        : "Not connected yet.",
                    installing ? ["install"] : [],
                  ),
        connected
          ? passed("capability", t.agentCheckCapability)
          : pending(
              "capability",
              t.agentCheckCapability,
              zh ? "等待连接建立。" : "Waiting for a connection.",
              ["connection"],
            ),
      ],
    };
  }
  const definition: AgentIntegrationDefinition = {
    adapter: "codex",
    name: "Codex",
    mode: "conversational",
    steering: "unverified",
    runtimeOptions: [{ id: "codex-cli", label: "CLI", runtimeContract: "cli" }],
    authenticationOptions: [
      {
        id: "account",
        label: "Account",
        credentialKind: "account",
        interaction: "login",
      },
    ],
    connectionProtocol: { kind: "acp", delivery: "managed" },
  };
  const noop = () => {};
  async function renderView() {
    applicationStore.setState((data) => {
      const operation = agentState === "connecting" ? "connect" : undefined;
      if (data.agentFeedback.operations.codex === operation) return data;
      const operations = { ...data.agentFeedback.operations };
      if (operation) operations.codex = operation;
      else delete operations.codex;
      return { agentFeedback: { ...data.agentFeedback, operations } };
    });
    const items = progressItems();
    const layers = agentLayers();
    const ui = (
      <>
        <style>
          {
            "main{max-width:1000px;margin:auto;padding:24px}main>section[aria-label]{margin-bottom:32px}"
          }
        </style>
        <ErrorNotifications>
          <main>
            {params.get("view") === "agent" ? (
              <AgentConnectionsPanel
                probes={[]}
                definitions={[definition]}
                configuration={{
                  revision: "fixture",
                  customAgents: [],
                  preferredAgents: [],
                  runtimeSelections: {},
                  authenticationSelections: {},
                }}
                error={null}
                connectionLayers={[layers]}
                metadataEntries={{}}
                modelsByAdapter={{}}
                connectionStatesByAdapter={{
                  codex: layers.connection.state as AgentConnectionState,
                }}
                connectionDetailsByAdapter={{}}
                onConnect={(adapter) => {
                  calls.push({ command: "connect", args: adapter });
                  agentState = "connecting";
                  renderView();
                }}
                onRunLogin={async (adapter) => {
                  calls.push({ command: "login", args: adapter });
                  agentState = "ready";
                  renderView();
                  return null;
                }}
                onOpenAuthConfiguration={noop}
                onSaveApiKey={async () => false}
                onRemoveApiKey={async () => false}
                onAuthenticationChange={noop}
                onUseSystem={noop}
                onUseCodexApp={noop}
                onPreferredAgentsChange={noop}
                t={t}
              />
            ) : (
              <>
                <section aria-label="Horizontal progress">
                  <StatusList
                    variant="progress"
                    orientation="horizontal"
                    label="Progress nodes"
                    items={items}
                  />
                </section>
                <section aria-label="Horizontal checks">
                  <CheckList
                    checks={checks()}
                    label="Check nodes"
                    t={t}
                    locale={locale}
                    orientation="horizontal"
                    density="compact"
                  />
                </section>
                <section aria-label="Vertical comfortable">
                  <CheckList
                    checks={checks()}
                    label="Vertical checks"
                    t={t}
                    locale={locale}
                  />
                </section>
                <section aria-label="Vertical compact">
                  <CheckList
                    checks={checks()}
                    label="Compact checks"
                    t={t}
                    locale={locale}
                    density="compact"
                  />
                </section>
                <section aria-label="Nested progress">
                  <StatusList variant="progress" label="Outer progress">
                    <StatusListItem
                      title="Outer"
                      status="running"
                      statusLabel={t.statusCheckRunning}
                      detail={
                        <StatusList variant="progress" label="Inner progress">
                          <StatusListItem
                            title="Inner"
                            status="pending"
                            statusLabel={t.statusCheckPending}
                          />
                        </StatusList>
                      }
                    />
                  </StatusList>
                </section>
              </>
            )}
          </main>
        </ErrorNotifications>
      </>
    );
    if (root) await root.rerender(ui);
    else root = await render(ui, { container });
  }
  mockIPC((command, args) => {
    calls.push({ command, args });
    if (command === "get_agent_connector_updates") return [];
    if (command === "get_agent_catalog")
      return {
        configurationRevision: "fixture",
        entries: {},
        definitions: [definition],
        connectionLayers: [agentLayers()],
      } satisfies AgentMetadataCache;
    return null;
  }, { shouldMockEvents: true });
  Object.assign(window, {
    statusListFixture: {
      calls,
      setChecksPassed: () => {
        checksPassed = true;
        renderView();
      },
      setAgent: (state: AgentState) => {
        agentState = state;
        renderView();
      },
    } satisfies StatusListFixtureApi,
  });
  await renderView();
  return root;
}
