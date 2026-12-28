import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { locales, type Locale } from "../../i18n/locales";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import type { IntentSelection } from "../../types/agentIntent";
import type { DefinitionPlanRecord } from "../../types/session";
import type { OpenSpecRuntimeStatus } from "../../types/semantics";
import type { Project } from "../../types/project";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentModelFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { ActionButton } from "../../components/ui/ActionButton";
import { NewSessionIcon } from "../../components/ui/icons";
import { AssistantThread } from "../chat/AssistantThread";
import { DefinitionPlanWorkspace } from "../chat/DefinitionPlanWorkspace";
import { ConversationActions } from "../exploration/useExploration";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { WorkPage } from "../exploration/WorkPage";
import { emptyCatalog, type Work } from "../exploration/work";
import { ProjectDesk } from "./ProjectDesk";
import { WorkspaceBack } from "./WorkspaceNavigation";
import { useFirstUseGuideChat } from "./FirstUseGuideChat";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";
import "../exploration/work.scss";
import "../exploration/exploration.scss";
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
  submission?: { draftId: string; session: EntrySession; content: string } | undefined;
  outcome?: "completed" | "failed";
  work?: Partial<Work>;
  planAvailable?: boolean;
  runToken: number;
};

function frame(overrides: Partial<Frame> = {}): Frame {
  return { locale: "zh-CN", view: "board", draft: null, chatSurface: { kind: "closed" }, selectedChatSessionId: null, selectedChatSession: null, plans: [], runToken: 0, ...overrides };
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
    conversation: { selectedChatSession: current.selectedChatSession, definitionPlans: current.plans,
      latestAgentTurn: current.outcome && { sessionId: current.selectedChatSessionId, outcome: current.outcome } },
    project: {
      projectScope: { store: { getState: () => ({ sessions: { draftSubmissions: current.submission ? { [current.submission.draftId]: current.submission } : {} } }) } },
      agentSessions: [],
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

const send = vi.fn(async () => ({ kind: "accepted" as const }));
const noop = () => {};
const openResult = vi.fn<Work["open"]>();
const saveResult = vi.fn<Work["save"]>(async () => "new-result");
const fresh = { instanceId: "draft-1", sessionSpace: "changes" as const, subject: null, contextChangeIds: [], trigger: "changesNewSession" as const };
const session = { id: "session-1", projectId: project.id, trigger: "changesNewSession", sessionSpace: "changes", subject: null } as EntrySession;

function Chat({ current, work }: { current: Frame; work: Work }) {
  const t = locales[current.locale];
  const key = current.draft ? "draft:" + current.draft.instanceId
    : current.submission?.session.id === current.selectedChatSessionId ? "draft:" + current.submission?.draftId : "other";
  const guide = useFirstUseGuideChat(key);
  return <ChatWorkspace scope="global" changeContext={null} title={t.newSession} chatLabel={t.discussion}
    backNavigation={<WorkspaceBack t={t} onBack={noop} />}
    viewTabs={current.selectedChatSession && <ConversationActions session={current.selectedChatSession} work={work} saved={null} onDismiss={noop} />}
    lifecycle={current.draft ? "draft" : "established"} archiveDisabled archiveLabel={t.archiveAgentSession}
    sessionViews={current.selectedChatSession ? ["definition-plan"] : []}
    projectPlanEntry={{ available: !!current.planAvailable || !!current.plans.length, retry: noop }}>
    <DefinitionPlanWorkspace identity={key} locale={current.locale} records={current.plans}
      materialRead={{ loaded: true, loading: false, error: null }} renderActions={() => null}>
    <div className="chat-workspace__feedback">{guide?.hint}</div>
    <AssistantThread {...assistantThreadFixtureProps({
      composerKey: key, composerIdentity: key, projectId: project.id, emptyContent: guide?.starter, emptyLabel: t.chatEmptyPrompt,
      locale: current.locale, inputPlaceholder: t.agentMessagePlaceholder, initializationState: "ready",
      agent: "codex", agents: [{ id: "codex", name: "Codex" }], model: "gpt", modelSelectionEnabled: true,
      models: [agentModelFixture({ id: "gpt", name: "GPT" })], permissionModes: ["requestApproval"],
      requestApprovalLabel: t.agentPermissionRequestApproval, agentLabel: t.agentPicker,
      sendLabel: t.agentSend, onSend: send,
    })} />
    </DefinitionPlanWorkspace>
  </ChatWorkspace>;
}

function Harness({ current, target }: { current: Frame; target: Project }) {
  const t = locales[current.locale];
  const work: Work = { current: { shelf: "recent" }, project: target.id, catalog: emptyCatalog, zh: current.locale === "zh-CN",
    index: { links: [], spaces: [], profiles: [] }, recent: [], go: noop, open: openResult, save: saveResult, retry: noop, loading: false, error: false, ...current.work };
  return <FirstUseGuide key={current.runToken} project={target} model={modelFor(current, setLocale)} agentActions={agentActions} projectActions={projectActions}>
    <ProjectDesk project={target} loadingChanges={false} selectedChangeId={null} changeStageLabel={stage => stage}
      onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => false} onAdvanceDraft={noop}
      onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={noop} sessionDropChangeId={null}
      onCreateChange={noop} activeSessionSpace="changes" onOpenBehavior={noop} onOpenChangeList={noop} behaviorPanel={null}
      behaviorCount={null} behaviorHeaderActions={null} behaviorContent={null} settingsOpen={false} onOpenSettings={noop}
      work={work} exploring={current.view === "board"} t={t} locale={current.locale} chatRail={null}
      newConversation={<ActionButton type="button" purpose="entry" className="chat-rail-new-session" aria-label={t.newSession}
        onClick={() => void draw(frame({ locale: current.locale, view: "chat", draft: fresh, chatSurface: { kind: "draft", draft: fresh } }))}>
        <NewSessionIcon /><span>{t.newSession}</span>
      </ActionButton>}
      workspaceContent={current.view === "chat" ? <Chat current={current} work={work} /> : <WorkPage work={work} chat={vi.fn()} sendEdit={vi.fn()} />}
    />
  </FirstUseGuide>;
}

async function capture(name: string) {
  if (import.meta.env.VITE_CAPTURE_GUIDE) await page.screenshot({ path: "../../../../../.test-results/guide-" + name + ".png" });
}

async function draw(next: Frame, target: Project = activeProject) {
  recent = next;
  workspaceStore.selectView(target.id, next.view);
  await view.rerender(<Harness current={next} target={target} />);
}

beforeEach(async () => {
  await page.viewport(1200, 760);
  mockIPC(command => command === "read_session_realtime_snapshot" ? sessionRealtimeSnapshot() : null, { shouldMockEvents: true });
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

afterEach(async () => {
  await cleanupReact();
  host.remove();
  clearMocks();
  vi.clearAllMocks();
  delete document.documentElement.dataset.reducedMotion;
  delete document.documentElement.dataset.theme;
});

async function advanceToAgent(t: (typeof locales)[Locale]) {
  for (const title of [t.firstUseGuideConcepts, t.firstUseGuideNodeTitle, t.firstUseGuideAgentTitle]) {
    await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
    await expect.element(page.getByRole("dialog", { name: title })).toBeVisible();
  }
}

async function openConcepts(locale: Locale = "zh-CN", captureConfig = false) {
  recent = frame({ locale });
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales[locale];
  if (captureConfig && import.meta.env.VITE_CAPTURE_GUIDE) {
    await expect.element(page.getByText(t.firstUseGuideLanguageTitle)).toBeVisible();
    await document.fonts.ready;
    await capture("concepts-config");
  }
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await expect.element(page.getByRole("dialog", { name: t.firstUseGuideConcepts })).toBeVisible();
  return t;
}

async function openTour(locale: Locale = "zh-CN") {
  const t = await openConcepts(locale);
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
  await page.getByRole("button", { name: t.firstUseGuideEnter, exact: true }).click();
  await expect.element(page.getByText(t.firstUseGuideStart)).toBeVisible();
  return t;
}

test.each([
  ["zh-CN", "desktop"], ["en-US", "desktop"],
  ["zh-CN", "compact"], ["en-US", "compact"],
] as const)("concepts appear before the session spotlight in %s (%s)", async (locale, layout) => {
  const compact = layout === "compact";
  const t = await openConcepts(locale, locale === "zh-CN" && !compact);
  document.documentElement.dataset.theme = compact ? "dark" : "light";
  if (compact) await page.viewport(560, 400);
  await document.fonts.ready;
  const dialog = page.getByRole("dialog", { name: t.firstUseGuideConcepts });
  const brand = document.querySelector(".first-use-guide__brand")!;
  expect(brand.textContent).toBe(t.brand);
  const panel = document.querySelector(".first-use-guide__panel")!.getBoundingClientRect();
  const bar = document.querySelector(".first-use-guide__steps")!;
  expect(bar.getAttribute("aria-label")).toBe(t.firstUseGuideProgress(2, 4));
  expect([...bar.querySelectorAll(".first-use-guide__step-label")].map(label => label.textContent)).toEqual([
    t.firstUseGuideStepLanguage, t.firstUseGuideStepConcepts, t.firstUseGuideStepNode, t.firstUseGuideStepAgent,
  ]);
  expect(bar.querySelector('[aria-current="step"] .first-use-guide__step-label')?.textContent).toBe(t.firstUseGuideStepConcepts);
  expect(bar.scrollWidth).toBeLessThanOrEqual(bar.clientWidth);
  if (!compact) {
    expect(getComputedStyle(brand).backgroundImage).toContain("/assets/brand/guide.svg");
    expect(brand.getBoundingClientRect().right).toBeCloseTo(panel.left);
  } else {
    expect(brand.getBoundingClientRect().bottom).toBeCloseTo(panel.top);
  }
  const nav = [...document.querySelectorAll('.desk-rail [data-section]:is([data-section="try"], [data-section="ship"], [data-section="space"])')];
  const rows = [...document.querySelectorAll(".guide-concepts section")];
  expect(rows.map(row => row.querySelector("strong")?.textContent)).toEqual(
    locale === "zh-CN" ? ["探索", "交付", "空间"] : ["Explore", "Deliver", "Spaces"],
  );
  expect(rows.map(row => row.querySelector("h2")?.textContent)).toEqual([
    t.firstUseGuideExploreQuestion, t.firstUseGuideDeliverQuestion, t.firstUseGuideSpaceQuestion,
  ]);
  expect(nav).toHaveLength(rows.length);
  rows.forEach((row, index) => {
    const entry = nav[index]!;
    expect(row.querySelector("strong")?.textContent).toBe(entry.getAttribute("aria-label"));
    expect(row.querySelector("svg")!.innerHTML).toBe(entry.querySelector("svg")!.innerHTML);
    expect(getComputedStyle(entry.querySelector("svg")!).color).toBe(getComputedStyle(entry).color);
    expect(getComputedStyle(row.querySelector("svg")!).color).not.toBe(getComputedStyle(entry).color);
  });
  expect(document.querySelector(".first-use-guide-ring, .first-use-guide-bubble")).toBeNull();
  const proceed = dialog.getByRole("button", { name: t.nextGuide, exact: true });
  await expect.element(proceed).toHaveFocus();
  const body = document.querySelector(".first-use-guide__content")!;
  expect(body.scrollWidth).toBeLessThanOrEqual(body.clientWidth);
  expect(body.scrollHeight).toBeLessThanOrEqual(body.clientHeight);
  expect(proceed.element().getBoundingClientRect().bottom).toBeLessThanOrEqual(innerHeight);
  await capture("concepts-" + layout + "-" + locale);
  await userEvent.keyboard("{Enter}");
  await expect.element(page.getByRole("dialog", { name: t.firstUseGuideNodeTitle })).toBeVisible();
  expect(bar.getAttribute("aria-label")).toBe(t.firstUseGuideProgress(3, 4));
  expect(document.querySelector(".first-use-guide-ring, .first-use-guide-bubble")).toBeNull();
  expect(desktop.complete).not.toHaveBeenCalled();
});

test("skipping from concepts ends the guide without prompting for a session", async () => {
  const t = await openConcepts();
  await page.getByRole("button", { name: t.firstUseGuideSkip, exact: true }).click();
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
  expect(document.querySelector(".guide-concepts, .first-use-guide-ring, .first-use-guide-bubble")).toBeNull();
});

function submitted(content: string, outcome: Frame["outcome"] = "completed") {
  return frame({
    view: "chat", chatSurface: { kind: "established", sessionId: session.id }, selectedChatSessionId: session.id,
    selectedChatSession: session, submission: { draftId: fresh.instanceId, session, content }, outcome,
  });
}

test("tour highlights real sections without navigating, returns focus and supports keyboard exit", async () => {
  const t = await openTour();
  document.querySelector<HTMLElement>(".board-main__content")?.click();
  expect(desktop.complete).not.toHaveBeenCalled();
  await userEvent.keyboard("{Tab}");
  const tour = page.getByRole("button", { name: t.firstUseGuideTour, exact: true });
  await expect.element(tour).toHaveFocus();
  await userEvent.keyboard("{Enter}");
  for (const key of ["home", "try", "ship", "space", "book"]) {
    const target = document.querySelector('.project-navigation button[data-section="' + key + '"]')!;
    await vi.waitFor(() => {
      expect(document.querySelector("#guide-tour-title")?.textContent).toBe(target.getAttribute("aria-label"));
      const ring = document.querySelector(".first-use-guide-ring")!.getBoundingClientRect();
      const rect = target.getBoundingClientRect();
      expect(ring.top).toBeCloseTo(rect.top - 4, 0);
      expect(ring.width).toBeCloseTo(rect.width + 8, 0);
    });
    if (key === "try") {
      await capture("tour");
      await page.getByRole("button", { name: t.firstUseGuideBack, exact: true }).click();
      await expect.element(page.getByText(t.firstUseGuideHome)).toBeVisible();
      await page.getByRole("button", { name: t.nextGuide, exact: true }).click();
    }
    await page.getByRole("button", { name: key === "book" ? t.firstUseGuideReturn : t.nextGuide, exact: true }).click();
  }
  await expect.element(page.getByRole("button", { name: t.newSession, exact: true })).toHaveFocus();
  expect(desktop.complete).not.toHaveBeenCalled();
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledTimes(1));
  expect(document.querySelector(".first-use-guide-bubble")).toBeNull();
});

function expectOnlyDismiss() {
  const buttons = [...document.querySelectorAll(".guide-follow-up button")];
  expect(buttons.map(button => button.textContent)).toEqual([locales[recent.locale].firstUseGuideDismiss]);
}

test.each(["Ask", "Try", "Plan"] as const)("the %s example sends the same payload as typing in an ordinary session", async choice => {
  const t = await openTour();
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button(t.newSession).click();
  await button(t[`firstUseGuide${choice}`]).click();
  const preview = choice === "Ask" ? t.firstUseGuideSpacePreview : choice === "Try" ? t.firstUseGuideTryPreview : t.firstUseGuidePlanPreview;
  await expect.element(page.getByText(preview, { exact: true })).toBeVisible();
  await button(t.firstUseGuideInsertExample).click();
  const content = choice === "Ask" ? t.firstUseGuideSample : choice === "Try" ? t.firstUseGuideTrySample : t.firstUseGuidePlanSample;
  await expect.element(page.getByRole("textbox")).toHaveValue(content);
  expect(send).not.toHaveBeenCalled();
  await button(t.agentSend).click();
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(1));
  expect(send).toHaveBeenCalledWith(content, [], expect.objectContaining({ model: "gpt" }), []);
  const guided = send.mock.calls[0];
  await draw(submitted(content));
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  const controls = () => [...document.querySelectorAll(".chat-workspace__header .explore-chat button")]
    .map(item => item.getAttribute("aria-label") ?? item.textContent);
  expect(controls()).toEqual(["新建实验", "保存到空间"]);
  desktop.preferences.mockResolvedValue({ setupGuideCompleted: true });
  const draft = { ...fresh, instanceId: "ordinary-draft" };
  await draw(frame({ runToken: 1, view: "chat", draft, chatSurface: { kind: "draft", draft } }));
  await vi.waitFor(() => expect(desktop.preferences).toHaveBeenCalledTimes(2));
  await expect.element(page.getByText(t.chatEmptyPrompt, { exact: true })).toBeVisible();
  expect(document.querySelector(".assistant-thread__empty button, .guide-starter")).toBeNull();
  await page.getByRole("textbox").fill(content);
  await button(t.agentSend).click();
  await vi.waitFor(() => expect(send).toHaveBeenCalledTimes(2));
  expect(send.mock.calls[1]).toEqual(guided);
  await draw({ ...submitted(content), runToken: 1, submission: { draftId: draft.instanceId, session, content } });
  expect(controls()).toEqual(["新建实验", "保存到空间"]);
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  expect(openResult).not.toHaveBeenCalled();
  expect(saveResult).not.toHaveBeenCalled();
});

test("an edited experiment uses the normal conversation header for creation and reopening", async () => {
  const t = await openTour();
  await page.getByRole("button", { name: t.newSession, exact: true }).click();
  await page.getByRole("button", { name: t.firstUseGuidePlan, exact: true }).click();
  await expect.element(page.getByText(t.firstUseGuidePlanSample)).toBeVisible();
  await page.getByRole("button", { name: t.firstUseGuideTry, exact: true }).click();
  await expect.element(page.getByText(t.firstUseGuideTrySample)).toBeVisible();
  await expect.element(page.getByRole("textbox")).toHaveValue("");
  await page.getByRole("button", { name: t.firstUseGuideInsertExample, exact: true }).click();
  const edited = t.firstUseGuideTrySample + " 两版都要能重新开始。";
  await page.getByRole("textbox").fill(edited);
  await expect.element(page.getByText(t.firstUseGuideReady)).toBeVisible();
  expect(send).not.toHaveBeenCalled();
  await draw(submitted(edited));
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  expect(document.querySelectorAll(".chat-workspace__header .explore-chat")).toHaveLength(1);
  const retry = vi.fn();
  await draw({ ...recent, work: { error: true, retry } });
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  expect(document.body.textContent).not.toContain(t.firstUseGuideTryHint);
  await page.getByRole("button", { name: "重新读取实验和空间", exact: true }).click();
  expect(retry).toHaveBeenCalledTimes(1);
  const trial = { id: "exp", title: "文案对照", space: "", source: session.id, created: 1, finished: null, revision: 1, versions: [] };
  await draw({ ...recent, work: { catalog: { ...emptyCatalog, experiments: [{ ...trial, id: "other", source: "other" }] } } });
  await page.getByRole("button", { name: "新建实验", exact: true }).click();
  await page.getByRole("textbox", { name: "实验名称" }).fill(trial.title);
  expect(saveResult).not.toHaveBeenCalled();
  await page.getByRole("dialog").getByRole("button", { name: "新建实验" }).click();
  expect(saveResult).toHaveBeenCalledWith({ kind: "startExperiment", space: "", title: trial.title }, session.id);
  expect(openResult).toHaveBeenCalledWith("experiment", "new-result");
  await draw({ ...recent, work: { catalog: { ...emptyCatalog, experiments: [trial] } } });
  await expect.element(page.getByText(t.firstUseGuideTryHint)).toBeVisible();
  expectOnlyDismiss();
  await page.getByRole("button", { name: "打开实验 · 文案对照", exact: true }).click();
  expect(openResult).toHaveBeenLastCalledWith("experiment", trial.id);
  expect(saveResult).toHaveBeenCalledTimes(1);
  expect(document.body.textContent).not.toContain(t.firstUseGuideBoardHint);
});

test("comparison hints require two active web workspaces from this conversation", async () => {
  const t = await openTour();
  await page.getByRole("button", { name: t.newSession, exact: true }).click();
  await draw(submitted(t.firstUseGuideTrySample));
  const trial = (id: string, source = session.id) => ({
    id, title: id, space: "", source, created: 1, finished: null, revision: 2, versions: [],
    workspace: { id: "work-" + id, title: id, source, created: 1, revision: 1, kind: "web" as const, entry: "index.html" },
  });
  const first = trial("删除前确认");
  const second = trial("删除后撤销");
  for (const other of [trial("无关", "other"), { ...second, finished: 2 }, { ...second, workspace: null }]) {
    await draw({ ...recent, work: { catalog: { ...emptyCatalog, experiments: [first, other] } } });
    await expect.element(page.getByText(t.firstUseGuideTryHint)).toBeVisible();
    expect(document.body.textContent).not.toContain(t.firstUseGuideCompareHint);
  }
  await draw({ ...recent, work: { catalog: { ...emptyCatalog, experiments: [first, second] } } });
  await expect.element(page.getByText(t.firstUseGuideCompareHint)).toBeVisible();
  expectOnlyDismiss();
  await page.getByRole("button", { name: "打开实验 · 删除前确认", exact: true }).click();
  expect(openResult).toHaveBeenCalledWith("experiment", first.id);
  expect(saveResult).not.toHaveBeenCalled();
});

test("the first-use change example opens a registered plan without overwriting a draft", async () => {
  const t = await openTour();
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button(t.newSession).click();
  await button(t.firstUseGuidePlan).click();
  await button(t.firstUseGuideInsertExample).click();
  await expect.element(page.getByRole("textbox")).toHaveValue(t.firstUseGuidePlanSample);
  await page.getByRole("textbox").fill("");
  await draw(submitted(t.firstUseGuidePlanSample));
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  expect(document.querySelector(".definition-plan-entry")).toBeNull();
  expect(document.body.textContent).not.toContain("填入登记请求");
  await page.getByRole("textbox").fill("保留这条草稿");
  await draw({ ...recent, planAvailable: true });
  await expect.element(page.getByText(t.firstUseGuidePlanHint)).toBeVisible();
  expectOnlyDismiss();
  await expect.element(page.getByRole("textbox")).toHaveValue("保留这条草稿");
  await button(t.firstUseGuideDismiss).click();
  await page.getByRole("button", { name: /^方案/ }).click();
  await expect.element(page.getByRole("dialog")).toBeVisible();
  await userEvent.keyboard("{Escape}");
  await expect.element(page.getByRole("textbox")).toHaveValue("保留这条草稿");
  expect(send).not.toHaveBeenCalled();
  expect(desktop.complete).not.toHaveBeenCalled();
});

test("the space example attaches this conversation only on submit and opens the linked space", async () => {
  const t = await openTour();
  const button = (name: string) => page.getByRole("button", { name, exact: true });
  await button(t.newSession).click();
  await button(t.firstUseGuideInsertExample).click();
  await draw(submitted(t.firstUseGuideSample));
  await button("保存到空间").click();
  await page.getByLabelText("空间名称").fill("项目入门");
  expect(saveResult).not.toHaveBeenCalled();
  await button("创建空间").click();
  expect(saveResult).toHaveBeenCalledWith({ kind: "create", title: "项目入门", profile: null, attach: true, idea: null }, session.id);
  const space = { id: "new-result", title: "项目入门", owner: "alex", created: 1, archived: false, pinned: false,
    waiting: false, assignable: true, lastHuman: 1, lastNote: null, running: false, needsInput: false, sessions: 1, notes: 0 };
  await draw({ ...recent, work: { index: { spaces: [space], profiles: [],
    links: [{ session: session.id, space: space.id, title: session.title, archived: false }] } } });
  await expect.element(page.getByText(t.firstUseGuideSpaceHint)).toBeVisible();
  expectOnlyDismiss();
  await page.getByRole("button", { name: /^所属空间 · 项目入门/ }).click();
  expect(openResult).toHaveBeenCalledWith("space", space.id);
  expect(saveResult).toHaveBeenCalledTimes(1);
});

test("a plain reply alone cannot create a guide result or choose a destination", async () => {
  const t = await openTour();
  await page.getByRole("button", { name: t.newSession, exact: true }).click();
  const text = "请带我看看项目结构";
  await page.getByRole("textbox").fill(text);
  await expect.element(page.getByRole("textbox")).toHaveValue(text);
  expect(document.body.textContent).not.toContain(t.firstUseGuideInsertExample);
  await draw(submitted(text, "failed"));
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  await draw(submitted(text));
  expect(document.querySelector(".guide-follow-up")).toBeNull();
  expect(saveResult).not.toHaveBeenCalled();
  expect(openResult).not.toHaveBeenCalled();
  const plan = { planId: "plan-1", creationSequence: 1, latestProposalEventId: "p", currentProposalEventId: "p",
    fingerprint: "fp", submissionEventId: null, terminal: false, abandoned: false, review, createdChange: null };
  await draw({ ...recent, plans: [plan] });
  await expect.element(page.getByText(t.firstUseGuidePlanHint)).toBeVisible();
  expect(document.body.textContent).not.toContain(t.firstUseGuideBoardHint);
  expect(desktop.complete).not.toHaveBeenCalled();
});

test("narrow English layout keeps the tour and editable choices within the window", async () => {
  await page.viewport(560, 620);
  document.documentElement.dataset.theme = "dark";
  const t = await openTour("en-US");
  const bounds = document.querySelector(".first-use-guide-bubble")!.getBoundingClientRect();
  expect(bounds.right).toBeLessThanOrEqual(innerWidth);
  expect(bounds.bottom).toBeLessThanOrEqual(innerHeight);
  await page.getByRole("button", { name: t.newSession, exact: true }).click();
  const insert = page.getByRole("button", { name: t.firstUseGuideInsertExample, exact: true });
  await expect.element(insert).toBeVisible();
  for (const [label, description] of [
    [t.firstUseGuideTry, t.firstUseGuideTryPreview],
    [t.firstUseGuidePlan, t.firstUseGuidePlanPreview],
    [t.firstUseGuideAsk, t.firstUseGuideSpacePreview],
  ] as const) {
    await page.getByRole("button", { name: label, exact: true }).click();
    await expect.element(page.getByText(description, { exact: true })).toBeVisible();
    const preview = document.querySelector(".guide-starter__preview")!;
    expect(preview.getBoundingClientRect().right).toBeLessThanOrEqual(innerWidth);
    expect(preview.scrollWidth).toBeLessThanOrEqual(preview.clientWidth);
    await expect.element(page.getByRole("textbox")).toHaveValue("");
  }
  await capture("compact");
  await insert.click();
  await expect.element(page.getByRole("textbox")).toHaveValue(t.firstUseGuideSample);
});

test("a new project walks from configuration to the guide discussion and completes on leaving", async () => {
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales["zh-CN"];
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  expect(setLocale).not.toHaveBeenCalled();
  await capture("language");
  await advanceToAgent(t);
  await page.getByRole("button", { name: t.firstUseGuideEnter, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide-ring")).not.toBeNull());
  expect(document.querySelector(".first-use-guide-blocker")).toBeNull();
  await vi.waitFor(() => expect(document.activeElement).toBe(document.querySelector('[data-guide-anchor="new-session"] button')));

  await capture("welcome");
  await page.getByRole("button", { name: t.newSession, exact: true }).click();
  await expect.element(page.getByText(t.firstUseGuideSample, { exact: true })).toBeVisible();
  await capture("starters");
  await page.getByRole("button", { name: t.firstUseGuideInsertExample, exact: true }).click();
  expect(workspaceStore.store.getState().projects["project-1"]?.composerDrafts["draft:draft-1"]).toBe(t.firstUseGuideSample);
  expect(document.querySelector<HTMLTextAreaElement>(".assistant-thread__input-area textarea")).toBe(document.activeElement);

  await expect.element(page.getByRole("textbox")).toHaveValue(t.firstUseGuideSample);
  expect(send).not.toHaveBeenCalled();
  await capture("draft");
  await draw(frame({
    view: "chat", chatSurface: { kind: "established", sessionId: "session-1" }, selectedChatSessionId: "session-1",
    selectedChatSession: session, submission: { draftId: fresh.instanceId, session, content: t.firstUseGuideSample },
    plans: [{ planId: "plan-1", creationSequence: 1, latestProposalEventId: "proposal-1", currentProposalEventId: "proposal-1", fingerprint: "fp", submissionEventId: null, terminal: false, abandoned: false, review, createdChange: { id: "change-1", projectId: "project-1", title: "简介", description: "d", stage: "Draft" } }],
  }));
  await vi.waitFor(() => expect(document.body.textContent).toContain(t.firstUseGuideBoardHint));
  expectOnlyDismiss();
  expect(openResult).not.toHaveBeenCalled();
  expect(saveResult).not.toHaveBeenCalled();
  await expect.element(page.getByRole("button", { name: /^方案/ })).toBeVisible();
  await page.getByRole("button", { name: t.firstUseGuideDismiss, exact: true }).click();
  expect(document.body.textContent).not.toContain(t.firstUseGuideBoardHint);

  const focusedBeforeFarewell = document.activeElement;
  document.documentElement.dataset.reducedMotion = "true";
  await draw(frame({ view: "board", chatSurface: { kind: "closed" }, submission: recent.submission }));
  await vi.waitFor(() => expect(document.body.textContent).toContain(t.firstUseGuideFarewell), { timeout: 3000 });
  const farewell = document.querySelector<HTMLElement>(".first-use-guide-toast");
  expect(farewell).not.toBeNull();
  expect(getComputedStyle(farewell!).pointerEvents).toBe("none");
  expect(getComputedStyle(farewell!).animationName).toBe("none");
  expect(document.activeElement).toBe(focusedBeforeFarewell);
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
  delete document.documentElement.dataset.reducedMotion;
});

test("going back keeps the saved configuration and does not mark the guide complete", async () => {
  const t = await openConcepts();
  const titles = [t.firstUseGuideLanguageTitle, t.firstUseGuideConcepts, t.firstUseGuideNodeTitle, t.firstUseGuideAgentTitle];
  async function navigate(button: string, step: number) {
    await page.getByRole("button", { name: button, exact: true }).click();
    await expect.element(page.getByRole("dialog", { name: titles[step - 1]! })).toBeVisible();
    expect(document.querySelector(".first-use-guide__steps")?.getAttribute("aria-label")).toBe(t.firstUseGuideProgress(step, 4));
  }
  await navigate(t.firstUseGuideBack, 1);
  expect(document.querySelector<HTMLInputElement>(".first-use-guide-language input[value='zh-CN']")?.checked).toBe(true);
  await navigate(t.nextGuide, 2);
  await navigate(t.nextGuide, 3);
  expect(document.body.textContent).toContain("/opt/node/bin/node");
  await navigate(t.nextGuide, 4);
  await navigate(t.firstUseGuideBack, 3);
  expect(document.body.textContent).toContain("/opt/node/bin/node");
  await navigate(t.firstUseGuideBack, 2);
  await navigate(t.firstUseGuideBack, 1);
  expect(desktop.complete).not.toHaveBeenCalled();
});

test("a failed completion keeps the guide open and a retry finishes it", async () => {
  desktop.complete.mockRejectedValueOnce(new Error("completion failed"));
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  const t = locales["zh-CN"];
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await advanceToAgent(t);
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
  await advanceToAgent(t);
  await page.getByRole("button", { name: t.firstUseGuideSkip, exact: true }).click();
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide")).toBeNull());
});

test("switching to another established session after inserting the example leaves without binding it", async () => {
  const t = locales["zh-CN"];
  const existing = { id: "old-session", trigger: "changesNewSession", sessionSpace: "changes", subject: null } as unknown as EntrySession;
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  await advanceToAgent(t);
  await page.getByRole("button", { name: t.firstUseGuideEnter, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide-ring")).not.toBeNull());
  const draft = { instanceId: "draft-switch", sessionSpace: "changes" as const, subject: null, contextChangeIds: [], trigger: "changesNewSession" as const };
  await draw(frame({ view: "chat", draft, chatSurface: { kind: "draft", draft } }));
  await page.getByRole("button", { name: t.firstUseGuideInsertExample, exact: true }).click();
  await draw(frame({
    view: "chat", chatSurface: { kind: "established", sessionId: existing.id }, selectedChatSessionId: existing.id,
    selectedChatSession: existing,
    plans: [{ planId: "plan-old", creationSequence: 1, latestProposalEventId: "proposal-old", currentProposalEventId: "proposal-old", fingerprint: "fp", submissionEventId: null, terminal: false, abandoned: false, review, createdChange: { id: "change-old", projectId: "project-1", title: "旧方案", description: "d", stage: "Draft" } }],
  }));
  await vi.waitFor(() => expect(desktop.complete).toHaveBeenCalledWith(true));
  expect(document.body.textContent).not.toContain(t.firstUseGuideFarewell);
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

test("English guide inserts the localized example and keeps the input editable", async () => {
  const t = locales["en-US"];
  recent = frame({ locale: "en-US" });
  view = await renderReact(<Harness current={recent} target={activeProject} />, { container: host });
  await vi.waitFor(() => expect(document.querySelector("#first-use-guide-title")?.textContent).toBe(t.firstUseGuideLanguageTitle));
  expect(setLocale).not.toHaveBeenCalled();
  await advanceToAgent(t);
  await page.getByRole("button", { name: t.firstUseGuideEnter, exact: true }).click();
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide-ring")).not.toBeNull());
  const draft = { instanceId: "draft-en", sessionSpace: "changes" as const, subject: null, contextChangeIds: [], trigger: "changesNewSession" as const };
  await draw(frame({ locale: "en-US", view: "chat", draft, chatSurface: { kind: "draft", draft } }));
  const insert = page.getByRole("button", { name: "Insert example", exact: true });
  await expect.element(insert).toBeVisible();
  await insert.click();
  expect(workspaceStore.store.getState().projects["project-1"]?.composerDrafts["draft:draft-en"]).toBe(t.firstUseGuideSample);
  await vi.waitFor(() => expect(document.querySelector(".first-use-guide-bubble")).toBeNull());
  const input = document.querySelector<HTMLTextAreaElement>(".assistant-thread__input-area textarea")!;
  expect(input).toBe(document.activeElement);
  expect(input.readOnly).toBe(false);
});
