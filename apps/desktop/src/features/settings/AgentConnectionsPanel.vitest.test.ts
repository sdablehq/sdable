import { createElement, type ComponentProps } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { createStore } from "zustand/vanilla";
import { expect, test } from "vitest";
import { AgentConnectionsPanel } from "./AgentConnectionsPanel";
import { ApplicationStoreContext } from "../../state/application/useApplicationStore";
import { applicationStore, type ApplicationAgentOperation, type ApplicationData } from "../../state/application/applicationStore";
import { locales } from "../../i18n/locales";
import { agentConfigurationFixture, agentConnectionLayersFixture, agentDefinitionFixture } from "../../../../../quality/fixtures/data/domain-data";

function panel(operations: Record<string, ApplicationAgentOperation | undefined>) {
  const original = applicationStore.getInitialState();
  const store = createStore<ApplicationData>(() => ({ ...original, agentFeedback: { ...original.agentFeedback, operations } }));
  const props: ComponentProps<typeof AgentConnectionsPanel> = {
    probes: [], configuration: agentConfigurationFixture(), error: null,
    modelsByAdapter: {}, metadataEntries: {}, connectionStatesByAdapter: {}, connectionDetailsByAdapter: {},
    definitions: [agentDefinitionFixture({ adapter: "codex", name: "Codex", mode: "conversational" })],
    connectionLayers: [agentConnectionLayersFixture({ adapter: "codex", nextAction: "connect", install: { state: "ready", detail: null, version: "1" } })],
    onConnect() {}, onRunLogin: async () => null, onOpenAuthConfiguration() {}, onSaveApiKey: async () => false,
    onRemoveApiKey: async () => false, onAuthenticationChange() {}, onUseSystem() {}, onUseCodexApp() {}, onPreferredAgentsChange() {}, t: locales["zh-CN"],
  };
  return renderToStaticMarkup(createElement(ApplicationStoreContext.Provider, { value: store }, createElement(AgentConnectionsPanel, props)));
}
test("the displayed Agent consumes its own A operation without being locked by another Agent", () => {
  expect(panel({ claude: "login" })).not.toContain("agent-connection-actions__status--loading");
  expect(panel({ codex: "login" })).toContain("agent-connection-actions__status--loading");
});
