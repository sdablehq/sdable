import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales, type Locale } from "../../i18n/locales";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import type { IntentSelection } from "../../types/agentIntent";
import type { DefinitionPlanRecord } from "../../types/session";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { Project } from "../../types/project";
import { FirstUseGuide } from "./FirstUseGuide";
import type { ProjectEntryModel } from "./useProjectEntryModel";
import type { useProjectEntryAgentActions } from "./useProjectEntryAgentActions";
import type { useProjectEntryProjectActions } from "./useProjectEntryProjectActions";

const desktop = vi.hoisted(() => ({
  preferences: vi.fn(async () => ({ setupGuideCompleted: false })),
  complete: vi.fn(async () => ({ setupGuideCompleted: true })),
}));
vi.mock("../../lib/desktop", async (importOriginal) => ({
  ...(await importOriginal<Record<string, unknown>>()),
  getSetupGuidePreferences: desktop.preferences,
  setGlobalSetupGuideCompleted: desktop.complete,
}));
vi.mock("../settings/AgentSettingsContent", () => ({ AgentSettingsContent: () => <div data-agent-settings="" /> }));

const nodeRuntime = {
  available: true, supported: true, command: "/opt/node/bin/node", version: "24.0.0",
  minimumVersion: "22.20.0", source: "selected", npm: { command: "/opt/node/bin/npm", version: "11.5.0" },
};
const runtime: OpenSpecRuntimeStatus = {
  checks: [], node: nodeRuntime, executionBasis: null, nodeCandidates: [nodeRuntime], nodeSelection: "selected",
  cliAvailable: true, cliPath: "/opt/node/bin/openspec", cliVersion: "1.0.0",
};
const selection: IntentSelection = {
  agent: "codex", model: "gpt", reasoningEffort: null, serviceTier: null, managedExecutionPermission: null,
  runtimeFingerprint: { agent: "codex", runtime: "cli" },
};
const review = { version: 1 as const, locale: "zh-CN" as const, description: "项目简介", documents: { proposal: "p", specs: [], design: "d", tasks: "t" } };
const project = { id: "project-1", name: "示例项目", available: true, sourcePath: "/tmp/example", managementPath: "/tmp/example/.sdable" } as Project;

type EntrySession = ProjectEntryModel["project"]["agentSessions"][number];

type Frame = {
  locale: Locale;
  view: "board" | "chat" | "detail";
  draft: ProjectEntryModel["navigation"]["pendingSessionRequest"];
  chatSurface: ProjectEntryModel["navigation"]["chatSurface"];
  selectedChatSessionId: string | null;
  selectedChatSession: ProjectEntryModel["conversation"]["selectedChatSession"];
  plans: DefinitionPlanRecord[];
  sessions: EntrySession[];
  runToken: number;
};

function frame(overrides: Partial<Frame> = {}): Frame {
  return { locale: "zh-CN", view: "board", draft: null, chatSurface: { kind: "closed" }, selectedChatSessionId: null, selectedChatSession: null, plans: [], sessions: [], runToken: 0, ...overrides };
}

function modelFor(current: Frame, setLocale: (locale: Locale) => void): ProjectEntryModel {
  return {
    application: {
      desktop: true, locale: current.locale, setLocale, t: locales[current.locale], runtime,
      runtimeHistorical: false, runtimeRefreshing: false, runtimeBusy: false, runtimeSettingsError: null,
      intentState: { projection: {
        configuration: { contentRevision: 1, revision: "r1", defaultSelections: [], intents: {}, subagentModelPreference: "balanced" },
        defaultStatuses: [], intentStatuses: {}, permissionModes: {}, retiredPromptFile: false, connectionError: null,
        triggerIntents: { changesNewSession: "discuss" },
        resolutions: { discuss: { intent: "discuss", revision: 1, selection, failures: [] } },
      } },
    },
    navigation: {
      settingsOpen: false, workspaceView: current.view, selectedChatSessionId: current.selectedChatSessionId,
      pendingSessionRequest: current.draft, chatSurface: current.chatSurface,
    },
    conversation: { selectedChatSession: current.selectedChatSession, definitionPlans: current.plans },
    project: {
      projectScope: { store: { getState: () => ({ sessions: { draftSubmissions: {} } }) } },
      agentSessions: current.sessions,
    },
  } as unknown as ProjectEntryModel;
}

const projectActions = {
  refreshNodeRuntime: vi.fn(), changeNodeRuntime: vi.fn(), pickNodeRuntime: vi.fn(),
} as unknown as ReturnType<typeof useProjectEntryProjectActions>;
const agentActions = {} as ReturnType<typeof useProjectEntryAgentActions>;

let recent: Frame;
let setLocale: (locale: Locale) => void;
let view: Awaited<ReturnType<typeof renderReact>>;
let host: HTMLDivElement;
let activeProject: Project;

function Harness({ current, target }: { current: Frame; target: Project }) {
  return <>
    <div data-guide-anchor="new-session"><button type="button">new session</button></div>
    <div className="assistant-thread__input-area"><textarea /></div>
    <div data-guide-anchor="board"><button type="button">board</button></div>
    <FirstUseGuide key={current.runToken} project={target} model={modelFor(current, setLocale)} agentActions={agentActions} projectActions={projectActions} />
  </>;
}

async function draw(next: Frame, target: Project = activeProject) {
  recent = next;
  await view.rerender(<Harness current={next} target={target} />);
}

beforeEach(() => {
  window.localStorage.clear();
  workspaceStore.store.setState({ selectedProjectId: null, projects: {} });
  host = document.createElement("div");
  document.body.append(host);
  setLocale = vi.fn<(locale: Locale) => void>();
  activeProject = project;
  recent = frame();
  desktop.preferences.mockResolvedValue({ setupGuideCompleted: false });
  desktop.complete.mockResolvedValue({ setupGuideCompleted: true });
  desktop.preferences.mockClear();
  desktop.complete.mockClear();
});

afterEach(async () => { await cleanupReact(); host.remove(); vi.clearAllMocks(); });

test("a new project walks from configuration to the guide discussion and completes on leaving", async () => {
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales["zh-CN"];
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  expect(setLocale).toHaveBeenCalledWith("en-US");
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideAgentTitle));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide-ring")).not.toBeNull());
  expect(document.querySelectorAll(".first-use-guide-blocker")).toHaveLength(4);
  await vi.waitFor(() => expect(document.activeElement).toBe(document.querySelector('[data-guide-anchor="new-session"] button')));

  const draft = { instanceId: "draft-1", sessionSpace: "changes" as const, subject: null, contextChangeIds: [], trigger: "changesNewSession" as const };
  await draw(frame({ view: "chat", draft, chatSurface: { kind: "draft", draft } }));
  await page.getByRole("button", { name: t.firstUseGuideInsertExample, exact: true }).click();
  expect(workspaceStore.store.getState().projects["project-1"]?.composerDrafts["draft:draft-1"]).toBe(t.firstUseGuideSample);
  expect(document.querySelector<HTMLTextAreaElement>(".assistant-thread__input-area textarea")).toBe(document.activeElement);

  const session = { id: "session-1", trigger: "changesNewSession", sessionSpace: "changes", subject: null };
  await draw(frame({
    view: "chat", chatSurface: { kind: "established", sessionId: "session-1" }, selectedChatSessionId: "session-1",
    selectedChatSession: session as unknown as NonNullable<Frame["selectedChatSession"]>,
    plans: [{ planId: "plan-1", creationSequence: 1, latestProposalEventId: "proposal-1", currentProposalEventId: "proposal-1", fingerprint: "fp", submissionEventId: null, terminal: false, abandoned: false, review, createdChange: { id: "change-1", projectId: "project-1", title: "简介", description: "d", stage: "Draft" } }],
  }));
  await vi.waitFor(() => expect(document.body.textContent).toContain(t.firstUseGuideBoardHint));
  await page.getByRole("button", { name: t.firstUseGuideDismiss, exact: true }).click();
  expect(document.body.textContent).not.toContain(t.firstUseGuideBoardHint);

  await draw(frame({ view: "board", chatSurface: { kind: "closed" } }));
  await vi.waitFor(() => expect(document.body.textContent).toContain(t.firstUseGuideFarewell), { timeout: 3000 });
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
});

test("going back keeps the saved configuration and does not mark the guide complete", async () => {
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales["zh-CN"];
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideNodeTitle));
  await page.getByRole("button", { name: t.firstUseGuideBack, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  expect(document.querySelector<HTMLInputElement>(".first-use-guide-language input[value='zh-CN']")?.checked).toBe(true);
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.body.textContent).toContain("/opt/node/bin/node"));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideAgentTitle));
  await page.getByRole("button", { name: t.firstUseGuideBack, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideNodeTitle));
  expect(document.body.textContent).toContain("/opt/node/bin/node");
  await page.getByRole("button", { name: t.firstUseGuideBack, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  expect(desktop.complete).not.toHaveBeenCalled();
});

test("a failed completion keeps the guide open and a retry finishes it", async () => {
  desktop.complete.mockRejectedValueOnce(new Error("completion failed"));
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales["zh-CN"];
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideAgentTitle));
  await page.getByRole("button", { name: t.firstUseGuideSkip, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide__error .error-projection")).not.toBeNull());
  expect(document.querySelector(".first-use-guide")).not.toBeNull();
  expect(desktop.complete).toHaveBeenCalledTimes(1);
  await page.getByRole("button", { name: t.retry, exact: true }).click();
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledTimes(2));
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide")).toBeNull());
});

test("skipping from the Agent page writes the application completion bit and closes", async () => {
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales["zh-CN"];
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideAgentTitle));
  await page.getByRole("button", { name: t.firstUseGuideSkip, exact: true }).click();
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide")).toBeNull());
});

test("switching to another established session after inserting the example leaves without binding it", async () => {
  const t = locales["zh-CN"];
  const existing = { id: "old-session", trigger: "changesNewSession", sessionSpace: "changes", subject: null } as unknown as EntrySession;
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideAgentTitle));
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide-ring")).not.toBeNull());
  const draft = { instanceId: "draft-switch", sessionSpace: "changes" as const, subject: null, contextChangeIds: [], trigger: "changesNewSession" as const };
  await draw(frame({ view: "chat", draft, chatSurface: { kind: "draft", draft }, sessions: [existing] }));
  await page.getByRole("button", { name: t.firstUseGuideInsertExample, exact: true }).click();
  await draw(frame({
    view: "chat", chatSurface: { kind: "established", sessionId: existing.id }, selectedChatSessionId: existing.id,
    selectedChatSession: existing, sessions: [existing],
    plans: [{ planId: "plan-old", creationSequence: 1, latestProposalEventId: "proposal-old", currentProposalEventId: "proposal-old", fingerprint: "fp", submissionEventId: null, terminal: false, abandoned: false, review, createdChange: { id: "change-old", projectId: "project-1", title: "旧方案", description: "d", stage: "Draft" } }],
  }));
  await vi.waitFor(() => expect(document.body.textContent).toContain(t.firstUseGuideFarewell), { timeout: 3000 });
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
  expect(document.body.textContent).not.toContain(t.firstUseGuideBoardHint);
});

test("an incomplete guide starts at the language page again after a restart", async () => {
  const t = locales["zh-CN"];
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await draw(frame({ runToken: 1 }));
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  expect(desktop.preferences).toHaveBeenCalledTimes(2);
});

test("a completed guide stays closed across a restart and another available project", async () => {
  desktop.preferences.mockResolvedValue({ setupGuideCompleted: true });
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  await vi.waitFor(() => expect(desktop.preferences).toHaveBeenCalledTimes(1));
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide")).toBeNull());
  await draw(frame({ runToken: 1 }));
  await vi.waitFor(() => expect(desktop.preferences).toHaveBeenCalledTimes(2));
  expect(document.querySelector(".first-use-guide")).toBeNull();
  await draw(frame({ runToken: 2 }), { ...project, id: "project-2" });
  await vi.waitFor(() => expect(desktop.preferences).toHaveBeenCalledTimes(3));
  expect(document.querySelector(".first-use-guide")).toBeNull();
});

test("an unavailable project does not mount the guide or read the completion bit", async () => {
  view = await renderReact(<Harness current={recent} target={{ ...project, available: false }} />, { container: host });
  await new Promise((done) => setTimeout(done, 50));
  expect(document.querySelector(".first-use-guide")).toBeNull();
  expect(desktop.preferences).not.toHaveBeenCalled();
});
