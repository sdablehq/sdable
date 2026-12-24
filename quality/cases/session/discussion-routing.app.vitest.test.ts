import { expect, type Page } from "@playwright/test";
import { inject } from "vitest";
import { agentSessionFixture, messagePartFixture } from "../../fixtures/data/domain-data";
import { intentFixture } from "../../fixtures/data/intent";
import { sessionRealtimeSnapshot } from "../../fixtures/data/session-realtime";
import { test, type InstallScenarioPageIpc } from "../../fixtures/tauri/scenario-page-ipc.ts";

test.override("actionTimeout", 5_000);
test.override("contextOptions", { viewport: { width: 1440, height: 960 }, reducedMotion: "no-preference" });
const projectId = "project:evidence-long";
const changeId = "change:evidence-long";
const common = { projectId, adapter: "codex", model: "model", status: "connected", providerSessionId: "bound" } as const;
const overall = agentSessionFixture({ ...common, id: "overall", title: "Project discussion", trigger: "changesNewSession" });
const subject = agentSessionFixture({ ...common, id: "subject", title: "Scoped discussion", trigger: "changeNewSession",
  subject: { kind: "change", changeId }, createdStage: "Running" });
const settings = agentSessionFixture({ ...common, id: "settings", title: "Preferences discussion", sessionSpace: "settings", trigger: "settingsNewSession" });
const sessions = [overall, subject, settings];
type Discussion = typeof overall;
type Control = {
  archives: string[];
  sends: string[];
  commands: string[];
  releaseArchive?: () => void;
  withPlans?: boolean;
  holdHistory?: string;
  releaseHistory?: () => void;
};
declare global {
  interface Window {
    routeControl: Control;
    routeFrames: { count: number; seen: string[]; errors: string[]; panels: boolean[] };
  }
}

async function openProject(page: Page, install: InstallScenarioPageIpc, settled?: "ready" | "stopped") {
  const worker = agentSessionFixture({ ...subject, id: "worker", trigger: "run", title: "Worker history" });
  const reviewer = agentSessionFixture({ ...subject, id: "reviewer", trigger: "evidenceReview", title: "Review history" });
  const workRound = settled ? {
    working: false, playing: false, awaitingHuman: false,
    round: { roundId: "round", ordinal: 1, role: "closed", expectedOutcome: "formalReview", outcome: settled },
    latestReview: { roundId: "round", submissionOrdinal: 1, approved: settled === "ready" ? true : null },
    workerSessionId: worker.id, latestSessionId: reviewer.id, lastActiveSessionId: reviewer.id,
    boundSessionIds: [worker.id, reviewer.id],
  } : null;
  await install(page, ({ sessions, intents, snapshot, changeId, part, workRound }) => {
    localStorage.setItem("sdable.locale", "en-US");
    const control: Control = window.routeControl = { archives: [], sends: [], commands: [] };
    window.scenarioPageIpc.respond("scenario", async (command, args, fallback) => {
      control.commands.push(command);
      const session = sessions.find(item => item.id === args.sessionId);
      const active = sessions.filter(item => item.status !== "archived");
      const row = (item: Discussion) => ({ session: { ...item }, eventCount: 2, unreadCount: 0, activeTurn: false, sessionViews: item.sessionSpace === "changes" ? ["definition-plan"] : [] });
      if (["send_agent_message", "start_and_send_agent_message", "enqueue_session_message"].includes(command)) control.sends.push(command);
      if (command === "get_agent_catalog") return {
        entries: { codex: { adapter: "codex", needsRefresh: false, runtimeFingerprint: intents.resolutions.discuss.selection!.runtimeFingerprint,
          models: [{ id: "model", name: "Model", isDefault: true, inputModalities: ["text"], imageInput: { accepted: false, reason: null },
            supportedReasoningEfforts: [], defaultReasoningEffort: null, supportedServiceTiers: [], defaultServiceTier: null }],
          probe: { id: "codex", name: "Codex", state: "ready", chatCapable: true } } },
        definitions: [], permissionModes: { codex: ["requestApproval"] }, configurationTests: { codex: { state: "passed" } },
        modelDiscovery: { codex: { state: "ready" } }, connectionStates: { codex: "connected" }, connectionDetails: {}, conversationAvailable: { codex: true },
      };
      if (command === "get_agent_intents") return intents;
      if (command === "get_agent_configuration") return { runtimeSelections: {}, authenticationSelections: {}, customAgents: [] };
      if (command === "get_project_session_page") return {
        sessions: active.filter(item => item.sessionSpace === "changes" && !item.subject)
          .map(({ id, projectId, title, sessionSpace }) => ({ session: { id, projectId, title, sessionSpace }, children: [] })), nextCursor: null,
      };
      if (command === "get_session_rail_changes") return {
        items: [{ change: { id: changeId, title: "Target change", stage: workRound?.round.outcome === "ready" ? "Ready" : "Running", createdAtMs: 1 }, workRound }],
        sessions: active.filter(item => item.subject).map(row), nextCursor: null,
      };
      if (command === "get_session_navigation_projection" && session) return row(session);
      if (command === "get_project_related_projection" && args.domain === "session") {
        return { revision: 1, sessions: active.filter(item => item.sessionSpace === args.sessionSpace).map(row) };
      }
      if (command === "read_session_realtime_snapshot") return { ...snapshot, sessionId: args.sessionId ?? null, changeId: args.changeId ?? null };
      if (command === "read_project_plan_entry" && control.withPlans && session?.id === "overall") {
        return { epoch: snapshot.epoch, sessionRevision: 1, available: true, complete: false, anchors: [],
          initiativeEntries: [{ initiativeId: "batch", initiativePlanId: "batch", versionId: "v1", title: "Release", complete: false }] };
      }
      if (command === "read_project_plan_entry") return { epoch: snapshot.epoch, sessionRevision: 1, available: false, complete: true, anchors: [] };
      if (command === "mark_agent_session_read") return { ...session };
      if (command === "list_agent_events" && session && session.id === control.holdHistory) {
        await new Promise<void>(resolve => { control.releaseHistory = resolve; });
      }
      if (command === "list_agent_events" && session) return {
        messages: [{ eventId: "question", sequence: 1, kind: "userMessage", content: "Ask " + session.id, source: "human", parts: [] },
          { eventId: "answer", sequence: 2, kind: "assistantMessage", content: "Body " + session.id,
          parts: [{ ...part, text: "Body " + session.id }] }],
        hasMore: false, beforeCursor: null, historySnapshotGeneration: 1, history: { kind: "loaded" },
        governanceEvents: [], governanceReadThroughSequence: null,
      };
      if (command === "archive_agent_session" && session) {
        control.archives.push(session.id);
        if (control.archives.length === 1) return {
          code: 30132, message: "Archive agent session failed.", data: { technicalDetail: "Archive refused for overall" },
        };
        if (control.archives.length === 2) await new Promise<void>(resolve => { control.releaseArchive = resolve; });
        session.status = "archived";
        session.revision++;
        await window.scenarioPageIpc.emit("sdable-projection-invalidated", {
          domain: "session", projectId: session.projectId, resourceId: session.id, revision: control.archives.length,
        });
        return { ...session };
      }
      if (["list_agent_turns", "list_action_executions", "get_startup_diagnostics", "get_change_interactions",
        "get_agent_authentication_statuses", "get_change_summary_sync_revisions", "read_empty_initiatives"].includes(command)) return [];
      if (command === "read_exploration") {
        if ((args.query as {kind:string}).kind === "catalog") return {
          experiments: [], changes: [], conversations: [], references: [], experimentChanges: [], experimentSpaces: [], changeSpaces: []
        };
        return {links: [], profiles: [], spaces: []};
      }
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
      if (command === "read_definition_materials") return {
        messages: [], beforeCursor: null, hasMore: false, historySnapshotGeneration: 1,
        messageRevisions: {}, governanceEvents: [], governanceReadThroughSequence: null,
        definitionSaveCommands: [], definitionSaveResults: [], history: { kind: "loaded" },
      };
      if (command === "get_project_execution_readiness") return {};
      if (command === "get_preview_runtime_status") return { services: [], hasStartTargets: false, configurationChanged: false, operating: false, execution: null };
      return fallback(command, args);
    });
  }, { sessions: settled ? [...sessions, worker, reviewer] : sessions, workRound, intents: intentFixture(),
    snapshot: sessionRealtimeSnapshot(), changeId, part: messagePartFixture({ id: "text", kind: "text", status: "complete" }) });
  await page.goto(`${inject("uiApplicationUrl")}?scenario=evidence-long`);
  await revealSessions(page);
  await expect(item(page, overall)).toBeVisible();
}

async function revealSessions(page: Page) {
  const trigger = page.locator("[data-conversations-trigger]");
  if (await trigger.getAttribute("aria-expanded") !== "true") await trigger.click();
  await expect(page.locator(".desk-drawer")).toBeVisible();
}
async function chooseSession(page: Page, session: Discussion) {
  await revealSessions(page);
  await item(page, session).click();
  await expect(page.locator(".desk-drawer")).toBeHidden();
}

const rail = (page: Page) => page.locator(".session-rail-panel:not([inert])");
const item = (page: Page, session: Discussion) => rail(page).locator(".global-work-item").filter({ hasText: session.title! });
// Appearance has a static chat sample that shares the message and input styles.
const composer = (page: Page) => page.locator(".chat-workspace .assistant-composer textarea");
const transcript = (page: Page) => page.locator(".chat-workspace .assistant-thread__viewport");
const button = (page: Page, name: string) => page.getByRole("button", { name, exact: true });

async function current(page: Page, session: Discussion, draft = "") {
  await expect(rail(page)).toHaveCount(1);
  await expect(page.locator(".chat-workspace")).toHaveCount(1);
  await expect(page.locator(".detail-workspace__body:visible")).toHaveCount(0);
  await expect(page.locator(".conversation-layer .chat-workspace")).toBeVisible();
  await expect(page.locator("main.board-main")).toHaveAttribute("inert");
  await expect(rail(page).locator('[aria-current="page"]')).toHaveCount(1);
  await expect(item(page, session)).toHaveAttribute("aria-current", "page");
  await expect(transcript(page)).toHaveCount(1);
  await expect(transcript(page)).toContainText("Body " + session.id);
  await expect(composer(page)).toHaveCount(1);
  await expect(composer(page)).toBeEditable();
  await expect(composer(page)).toHaveValue(draft);
  for (const other of sessions.filter(item => item.id !== session.id)) {
    await expect(transcript(page)).not.toContainText("Body " + other.id);
  }
  console.log(session.id, await transcript(page).innerText(), { draft: await composer(page).inputValue() });
}

async function updateAnswer(page: Page, session: Discussion, text: string, revision = 1) {
  console.log("Inject message update", { session: session.id, text, revision });
  await page.evaluate(payload => window.scenarioPageIpc.emit("sdable-agent-message-updated", payload), {
    sessionId: session.id, streamSessionId: "stream-" + session.id, eventId: "answer", sequence: 2,
    historySnapshotGeneration: 1, revision, partCount: 1,
    parts: [{ index: 0, part: messagePartFixture({ id: "text", kind: "text", status: "complete", text }), appendText: false }],
  });
}

async function observeRoutes(page: Page) {
  await page.evaluate(sessions => {
    const frames: Window["routeFrames"] = window.routeFrames = { count: 0, seen: [], errors: [], panels: [] };
    const entrance = document.querySelector(".desk-create .chat-rail-new-session")!.getBoundingClientRect();
    const sample = () => {
      frames.count++;
      const panels = document.querySelectorAll(".session-rail-panel:not([inert])");
      const selected = panels[0]?.querySelectorAll('.global-work-item[aria-current="page"]');
      const current = sessions.find(session => selected?.[0]?.textContent?.includes(session.title!));
      const threads = document.querySelectorAll(".chat-workspace .assistant-thread__viewport");
      const inputs = document.querySelectorAll<HTMLTextAreaElement>(".chat-workspace .assistant-composer textarea");
      const text = threads[0]?.textContent ?? "";
      const draft = inputs[0]?.value ?? "";
      const entries = document.querySelectorAll(".desk-create .chat-rail-new-session");
      const entry = entries[0]?.getBoundingClientRect();
      if (panels.length !== 1 || (selected?.length ?? 0) > 1 || threads.length > 1 || inputs.length > 1 ||
          entries.length !== 1 || !entry || entry.x !== entrance.x || entry.y !== entrance.y) {
        frames.errors.push("duplicate content, rail or moving new-session entry");
      }
      if (text.includes("Late ") || sessions.some(s => s.id !== current?.id &&
          (text.includes("Body " + s.id) || text.includes("Ask " + s.id) || draft === "Draft " + s.id))) {
        frames.errors.push(JSON.stringify({ current: current?.id, text, draft }));
      }
      if (current && draft === "Draft " + current.id && text.includes("Body " + current.id) && frames.seen.at(-1) !== current.id) {
        frames.seen.push(current.id);
      }
      const drawer = document.querySelector<HTMLElement>(".desk-drawer")!;
      if (frames.panels.at(-1) !== drawer.inert) frames.panels.push(drawer.inert);
      if (drawer.inert && drawer.contains(document.activeElement)) frames.errors.push("focus stuck inside hidden drawer");
      requestAnimationFrame(sample);
    };
    requestAnimationFrame(sample);
  }, sessions);
}

async function dragHeader(page: Page, selector: string) {
  const point = await page.locator(selector).evaluate(header => {
    const rect = header.getBoundingClientRect();
    const y = rect.y + rect.height / 2;
    for (let x = rect.right - 3; x > rect.left; x -= 3) {
      if (document.elementFromPoint(x, y) === header && header.hasAttribute("data-tauri-drag-region")) return { x, y };
    }
    return null;
  });
  expect(point).not.toBeNull();
  await page.mouse.move(point!.x, point!.y);
  await page.mouse.down();
  await page.mouse.move(point!.x - 32, point!.y + 16, { steps: 5 });
  await page.mouse.up();
  console.log("Chromium drag-region hit", selector, point);
}

for (const outcome of ["ready", "stopped"] as const) {
  test(`settled ${outcome} opens worker history from the rail even when the latest binding is a reviewer`, async ({ page, installScenarioPageIpc }) => {
    await openProject(page, installScenarioPageIpc, outcome);
    await chooseSession(page, overall);
    await expect(transcript(page)).toContainText("Body overall");
    const summary = rail(page).locator(".chat-change-group__work-round");
    await expect(summary).toHaveAttribute("data-activity", "settled");
    await expect(rail(page)).not.toContainText("Review history");
    await expect(rail(page)).not.toContainText("Worker history");
    await page.waitForFunction(() => window.routeControl.commands.includes("plugin:window|set_position"));
    await expect(page.locator(".project-window-error")).toHaveCount(0);
    await page.evaluate(() => { window.routeControl.commands.length = 0; });
    await revealSessions(page);
    await summary.click();
    await expect(transcript(page)).toContainText("Body worker");
    await expect(transcript(page)).not.toContainText("Body reviewer");
    await expect(summary).toHaveAttribute("aria-current", "page");
    const { sends, commands } = await page.evaluate(() => window.routeControl);
    console.log(outcome, await summary.innerText(), await transcript(page).innerText(), commands);
    expect(sends).toEqual([]);
    expect(commands).toContain("list_agent_events");
    expect(commands.filter(command => !/^(get_|list_|read_|query_|mark_agent_session_read$)/.test(command))).toEqual([]);
  });
}

test("Switching conversations preserves the workspace and keeps drafts separate across tabs", async ({ page, installScenarioPageIpc, outputPath }) => {
  await openProject(page, installScenarioPageIpc);
  const nav = page.locator(".desk-rail");
  const active = nav.locator("[aria-current=page]");
  await expect(active).toHaveAccessibleName("Deliver");
  await chooseSession(page, overall);
  await current(page, overall);
  await composer(page).fill("Unsent project draft");
  await page.screenshot({ path: outputPath("project-conversation.png") });
  await chooseSession(page, subject);
  await current(page, subject);
  await composer(page).fill("Unsent Change draft");
  await page.setViewportSize({ width: 800, height: 760 });
  await expect(page.locator(".conversation-close")).toBeInViewport();
  const actions = page.locator(".conversation-layer .chat-workspace__side-trigger").filter({ hasText: "Session actions" });
  await expect(actions).toHaveAttribute("aria-expanded", "false");
  const reading = page.locator(".conversation-layer .chat-workspace__content");
  await expect.poll(() => reading.evaluate(node => parseFloat(getComputedStyle(node).paddingInlineStart))).toBeGreaterThan(0);
  await page.screenshot({ path: outputPath("change-conversation-narrow.png"), animations: "disabled" });
  await actions.click();
  await expect(page.locator(".conversation-layer .chat-workspace__side--right")).toBeVisible();
  await page.keyboard.press("Escape");
  await expect(actions).toHaveAttribute("aria-expanded", "false");
  await expect(active).toHaveAccessibleName("Deliver");
  await page.locator(".conversation-close").click();
  await expect(page.locator(".conversation-layer")).toHaveCount(0);
  await expect(active).toHaveAccessibleName("Deliver");
  await page.setViewportSize({ width: 1440, height: 960 });
  await button(page, "Home").click();
  await expect(page.locator(".conversation-layer")).toHaveCount(0);
  await chooseSession(page, overall);
  await current(page, overall, "Unsent project draft");
  await expect(active).toHaveAccessibleName("Home");
  await nav.getByRole("button", { name: "Deliver", exact: true }).click();
  await expect(page.locator(".conversation-layer")).toHaveCount(0);
  await chooseSession(page, subject);
  await current(page, subject, "Unsent Change draft");
  await nav.getByRole("button", { name: "Settings", exact: true }).click();
  await expect(page.locator(".settings-surface")).toBeVisible();
  await nav.getByRole("button", { name: "Home", exact: true }).click();
  await expect(page.locator(".conversation-layer")).toHaveCount(0);
  await expect(active).toHaveAccessibleName("Home");
  expect(await page.evaluate(() => window.routeControl.sends)).toEqual([]);
});

test("project and Change discussions keep independent histories and drafts through Settings", async ({ page, installScenarioPageIpc }) => {
  await openProject(page, installScenarioPageIpc);
  await observeRoutes(page);
  await chooseSession(page, overall);
  await current(page, overall);
  await composer(page).fill("Draft overall");
  await dragHeader(page, ".chat-workspace__header");
  await dragHeader(page, ".desk-brand__row");
  await current(page, overall, "Draft overall");
  await updateAnswer(page, overall, "Body overall live");
  await expect(transcript(page)).toContainText("Body overall live");
  await chooseSession(page, subject);
  await updateAnswer(page, overall, "Late overall", 2);
  await current(page, subject);
  await composer(page).fill("Draft subject");
  await updateAnswer(page, subject, "Body subject live");
  await expect(transcript(page)).toContainText("Body subject live");
  await expect(transcript(page)).not.toContainText("Late overall");
  await chooseSession(page, overall);
  await updateAnswer(page, subject, "Late subject", 2);
  await current(page, overall, "Draft overall");
  await expect(transcript(page)).not.toContainText("Late subject");
  await chooseSession(page, subject);
  await current(page, subject, "Draft subject");
  await button(page, "Settings").click();
  await dragHeader(page, ".settings-frame__header");
  await expect(page.locator(".session-rail-panel--leaving")).toHaveCount(0);
  for (const name of ["Appearance", "General"]) {
    await button(page, name).click();
    await expect(button(page, name)).toHaveAttribute("aria-current", "page");
    await expect(item(page, settings)).toBeEnabled();
    await expect(rail(page).locator(".global-work-item")).toHaveCount(1);
    await expect(page.locator(".chat-workspace")).toHaveCount(0);
    await expect(transcript(page)).toHaveCount(0);
    await expect(composer(page)).toHaveCount(0);
    console.log("Settings section and active list", name, await rail(page).innerText());
  }
  await chooseSession(page, settings);
  await updateAnswer(page, subject, "Late subject", 3);
  await current(page, settings);
  await composer(page).fill("Draft settings");
  await updateAnswer(page, settings, "Body settings live");
  await expect(transcript(page)).toContainText("Body settings live");
  await current(page, settings, "Draft settings");
  await page.waitForFunction(() => window.routeFrames.seen.includes("settings"));
  const frames = await page.evaluate(() => window.routeFrames);
  console.log("Chromium route frames", frames);
  expect(frames.errors).toEqual([]);
  expect(frames.seen).toEqual(["overall", "subject", "overall", "subject", "settings"]);
  expect(frames.panels).toContain(true);
  expect(frames.panels).toContain(false);
  expect(frames.panels.at(-1)).toBe(true);
});

test("archive failure preserves the discussion and late success leaves the new selection alone", async ({ page, installScenarioPageIpc }) => {
  await openProject(page, installScenarioPageIpc);
  await chooseSession(page, overall);
  await current(page, overall);
  await composer(page).fill("Keep after failure");
  const archive = button(page, "Archive conversation");
  const feedback = page.locator(".chat-workspace__feedback");
  const failure = feedback.locator(".error-projection__code").filter({ hasText: "30132" });
  await archive.click();
  await expect.poll(() => page.evaluate(() => window.routeControl.archives)).toEqual(["overall"]);
  await expect(failure).toBeVisible();
  await expect(feedback.locator(".error-projection__summary")).toHaveText("Archive agent session failed.");
  await expect(feedback.locator(".session-runtime-error")).toHaveCount(0);
  console.log("Overall archive rejection", await feedback.innerText());
  await expect(archive).toBeEnabled();
  await current(page, overall, "Keep after failure");
  await chooseSession(page, subject);
  await current(page, subject);
  await expect(failure).toHaveCount(0);
  await chooseSession(page, overall);
  await current(page, overall, "Keep after failure");
  await archive.click();
  await page.waitForFunction(() => !!window.routeControl.releaseArchive);
  await expect(button(page, "Archiving…")).toBeDisabled();
  await expect(failure).toHaveCount(0);
  await chooseSession(page, subject);
  await current(page, subject);
  await composer(page).fill("Keep after late success");
  await page.evaluate(() => window.routeControl.releaseArchive!());
  await expect(item(page, overall)).toHaveCount(0);
  await current(page, subject, "Keep after late success");
  await expect(failure).toHaveCount(0);
  await expect(archive).toBeEnabled();
  await expect(button(page, "Summarize as Change")).toHaveCount(0);
  await button(page, "Settings").click();
  await chooseSession(page, settings);
  await current(page, settings);
  await archive.click();
  await expect(page.locator(".settings-surface")).toBeVisible();
  await expect(page.locator(".desk-rail [aria-current=page]")).toHaveAccessibleName("Settings");
  await expect(item(page, settings)).toHaveCount(0);
  await expect(transcript(page)).toHaveCount(0);
  await expect(composer(page)).toHaveCount(0);
  const archives = await page.evaluate(() => window.routeControl.archives);
  console.log("Archive requests, active workspace", archives, await page.locator(".desk-rail [aria-current=page]").getAttribute("aria-label"));
  expect(archives).toEqual(["overall", "overall", "settings"]);
});

test("session actions follow persisted proposal and initiative entries, independent of transcript loading", async ({ page, installScenarioPageIpc }) => {
  await openProject(page, installScenarioPageIpc);
  await page.evaluate(() => { window.routeControl.withPlans = true; });
  const actions = page.locator(".chat-workspace__session-actions");
  const entries = actions.locator(".definition-plan-entry button");
  const summarize = button(page, "Summarize as Change");
  await page.locator(".desk-create .chat-rail-new-session").click();
  await expect(composer(page)).toBeEditable();
  await expect(summarize).toHaveCount(0);
  for (const session of [subject, overall, settings]) {
    if (session === settings) await button(page, "Settings").click();
    if (session === overall) await page.evaluate(id => { window.routeControl.holdHistory = id; }, session.id);
    await chooseSession(page, session);
    if (session === overall) {
      await page.waitForFunction(() => !!window.routeControl.releaseHistory);
      await expect(item(page, overall)).toHaveAttribute("aria-current", "page");
      await expect(summarize).toHaveCount(0);
      await expect(entries).toHaveCount(2);
      await page.evaluate(() => window.routeControl.releaseHistory!());
    }
    await current(page, session);
    await expect(summarize).toHaveCount(0);
    await expect(entries).toHaveCount(session === overall ? 2 : 0);
    if (session === overall) {
      await expect(entries).toHaveText(["Proposal", "Initiative"]);
      await composer(page).fill("Keep this context");
      for (const entry of [entries.first(), entries.last()]) {
        await entry.click();
        const dialog = page.getByRole("dialog");
        await expect(dialog).toBeVisible();
        await dialog.getByRole("button", { name: "Close", exact: true }).click();
        await expect(dialog).toBeHidden();
        await expect(composer(page)).toHaveValue("Keep this context");
      }
    }
  }
  await expect(composer(page)).toHaveValue("");
  expect(await page.evaluate(() => window.routeControl.sends)).toEqual([]);
});
