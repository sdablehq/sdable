import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import { agentIntentCopy } from "../../i18n/agentIntentCopy";
import type { AgentConfiguration, AgentMetadataCache, AgentModelOption, AgentProbe } from "../../types/session";
import type { IntentProjection, IntentSelection } from "../../types/agentIntent";
import { AgentSettingsContent } from "./AgentSettingsContent";

const connections = vi.hoisted(() => ({ props: null as Record<string, unknown> | null }));
vi.mock("./AgentConnectionsPanel", () => ({
  AgentConnectionsPanel: (props: Record<string, unknown>) => { connections.props = props; return <div data-agent-connections="" />; },
}));

const probe: AgentProbe = {
  id: "codex", name: "Codex", runtimeContract: "codex", state: "ready", executablePath: "/opt/codex", version: "1",
  account: null, accountSignedIn: true, accountAuthenticationChecked: true, accountAuthenticationDetail: null,
  apiKeyStored: false, authenticated: true, authMethod: "cli", chatCapable: true, customPath: false, detail: null,
};
const model: AgentModelOption = {
  id: "gpt", name: "GPT", description: null, isDefault: true, inputModalities: ["text"],
  imageInput: { accepted: false, reason: null }, defaultReasoningEffort: null, supportedReasoningEfforts: [],
  defaultServiceTier: null, supportedServiceTiers: [],
};
const selection: IntentSelection = {
  agent: "codex", model: "gpt", reasoningEffort: null, serviceTier: null, managedExecutionPermission: "fullAccess",
  runtimeFingerprint: { agent: "codex", runtime: "cli" },
};
const configuration: AgentConfiguration = {
  revision: "c1", customAgents: [], runtimeSelections: {}, authenticationSelections: {},
};
const metadata: AgentMetadataCache = {
  configurationRevision: "c1",
  initializationStates: { codex: "ready" },
  permissionModes: { codex: ["fullAccess", "approveForMe", "requestApproval"] },
  modelDiscovery: { codex: { state: "ready", detail: null } },
  entries: { codex: { adapter: "codex", runtimeFingerprint: { agent: "codex", runtime: "cli" }, probe, models: [model], executablePath: "/opt/codex", version: "1", versionMajor: 1, validatedAtMs: 1 } },
  definitions: [{ adapter: "codex", name: "Codex", mode: "conversational", runtimeOptions: [], authenticationOptions: [], connectionProtocol: null, steering: "nativeBoundary" }],
  customAgents: [],
};
const projection: IntentProjection = {
  configuration: { contentRevision: 1, revision: "r1", defaultSelections: [selection], intents: {}, subagentModelPreference: "balanced" },
  defaultStatuses: [{ state: "qualified" }], intentStatuses: {},
  permissionModes: { codex: ["requestApproval", "fullAccess"] }, retiredPromptFile: false, connectionError: null,
  triggerIntents: {} as IntentProjection["triggerIntents"],
  resolutions: {
    discuss: { intent: "discuss", revision: 1, selection, failures: [] },
    draft: { intent: "draft", revision: 1, selection, failures: [] },
    execute: { intent: "execute", revision: 1, selection, failures: [] },
    observe: { intent: "observe", revision: 1, selection, failures: [] },
    review: { intent: "review", revision: 1, selection, failures: [] },
  },
};
const intentState = { projection, saving: false, error: null, save: vi.fn(), refresh: vi.fn() };

function modelFor() {
  return {
    application: {
      t: locales["zh-CN"], locale: "zh-CN", agentProbes: [probe], agentConfiguration: configuration,
      agentMetadata: metadata, agentModels: { codex: [model] }, agentSettingsError: null,
      agentCatalogHistorical: false, agentCatalogReadError: null, intentState,
    },
  } as unknown as Parameters<typeof AgentSettingsContent>[0]["model"];
}

afterEach(async () => { await cleanupReact(); vi.clearAllMocks(); connections.props = null; });

test("the shared Agent content reads the saved default Agent and model from the intent projection", async () => {
  await renderReact(<AgentSettingsContent model={modelFor()} agentActions={{} as Parameters<typeof AgentSettingsContent>[0]["agentActions"]} onOpenRuntimeSettings={() => {}} />);
  await vi.waitFor(() => expect(document.body.textContent).toContain("Codex"));
  expect(document.body.textContent).toContain("GPT");
  expect(document.body.textContent).toContain(agentIntentCopy["zh-CN"].defaultTitle);
  expect(connections.props?.configuration).toBe(configuration);
  const copy = agentIntentCopy["zh-CN"];
  await page.getByRole("textbox", { name: copy.prompt, exact: true }).fill("自定义说明");
  await page.getByRole("button", { name: copy.save, exact: true }).click();
  await vi.waitFor(() => expect(intentState.save).toHaveBeenCalledOnce());
  const [revision, saved] = intentState.save.mock.calls[0]!;
  expect(revision).toBe("r1");
  expect(saved.defaultSelections[0]).toMatchObject({ agent: "codex", model: "gpt" });
});

test("Observe shares application selection, save and inherited defaults without project credentials", async () => {
  await renderReact(<AgentSettingsContent model={modelFor()} agentActions={{} as Parameters<typeof AgentSettingsContent>[0]["agentActions"]} onOpenRuntimeSettings={() => {}} />);
  await page.getByRole("tab", { name: "Observe 当前 Agent" }).click();
  await page.getByLabelText(/^启用独立观察/).click();
  const copy = agentIntentCopy["zh-CN"];
  await expect.element(page.getByRole("checkbox", { name: copy.inherit })).toBeChecked();
  await expect.element(page.getByLabelText("允许主 Agent 在下一轮补漏")).toBeChecked();
  expect(document.querySelector("#intent-editor-observe input[type=password]")).toBeNull();
  await page.getByLabelText("允许主 Agent 在下一轮补漏").click();
  await page.getByRole("button", { name: copy.save, exact: true }).click();
  await vi.waitFor(() => expect(intentState.save).toHaveBeenCalledOnce());
  expect(intentState.save.mock.calls[0]![1].intents.observe).toMatchObject({
    selection: null, preferSubagents: false, observation: { independent: true, assist: false },
  });
});

test.each([true, false])("saved resolution and repair stay in sync for explicit=%s", async explicit => {
  const rejected = { ...selection, agent: "first", runtimeFingerprint: { agent: "first", runtime: "cli" } };
  const model = modelFor();
  const copy = agentIntentCopy["zh-CN"];
  model.application.agentMetadata = { ...metadata, definitions: [...metadata.definitions, { ...metadata.definitions[0]!, adapter: "first", name: "First" }] };
  model.application.intentState = { ...model.application.intentState, projection: {
    ...projection, connectionRevision: "c1",
    configuration: { ...projection.configuration, defaultSelections: [rejected, selection],
      intents: explicit ? { discuss: { selection: { ...rejected, managedExecutionPermission: null }, prompt: null, preferSubagents: false } } : {} },
    resolutions: { ...projection.resolutions, discuss: {
      intent: "discuss", revision: 1, selection: explicit ? null : selection, failures: ["private diagnostic"],
      rejections: [{ agent: "first", model: "gpt", reason: "authentication" }],
    } },
  } };
  const draw = () => <AgentSettingsContent model={model} agentActions={{} as Parameters<typeof AgentSettingsContent>[0]["agentActions"]} onOpenRuntimeSettings={() => {}} />;
  const view = await renderReact(draw());
  const result = () => document.querySelector(".agent-intents__resolution")?.textContent;
  await vi.waitFor(() => expect(result()).toContain(copy.reasons.authentication));
  expect(result()).not.toContain("private diagnostic");
  expect(document.querySelector("#intent-summary-discuss")?.textContent).toContain(explicit ? copy.blocked : "Codex");
  await page.getByRole("button", { name: copy.repair, exact: true }).click();
  expect(connections.props?.repair).toMatchObject({ adapter: "first" });
  (connections.props?.onReturnToIntent as () => void)();
  expect(document.activeElement?.id).toBe("intent-editor-discuss");
  model.application.agentCatalogHistorical = true;
  await view.rerender(draw());
  expect(result()).toContain(copy.unknown);
  expect(result()).not.toContain("Codex");
});
