import { expect, type Page } from "@playwright/test";
import { inject } from "vitest";
import { defaultAppearance } from "../../../apps/desktop/src/preferences/appearance";
import { agentSessionFixture, agentTurnFixture } from "../../fixtures/data/domain-data";
import { intentFixture } from "../../fixtures/data/intent";
import { sessionRealtimeSnapshot } from "../../fixtures/data/session-realtime";
import { test } from "../../fixtures/tauri/scenario-page-ipc.ts";

async function focusRing(page: Page, name: "Send" | "Stop") {
  const composer = page.locator(".assistant-composer");
  const action = composer.getByRole("button", { name, exact: true });
  await expect(action).toBeEnabled();
  await composer.locator("textarea").focus();
  for (let i = 0; i < 10; i++) {
    await page.keyboard.press("Tab");
    if (await action.evaluate(el => el.matches(":focus-visible"))) break;
  }
  await expect(action).toBeFocused();
  const { x, y, width, height, outline, offset, color } = await action.evaluate(el => {
    const { x, y, width, height } = el.getBoundingClientRect();
    const css = getComputedStyle(el);
    return { x, y, width, height, outline: css.outlineWidth + " " + css.outlineStyle, offset: css.outlineOffset, color: css.outlineColor };
  });
  const clip = { x: Math.round(x) - 5, y: Math.round(y) - 5, width: width + 10, height: height + 10 };
  const image = await page.screenshot({ clip, scale: "css" });
  const edges = await page.evaluate(async ({ data, color }) => {
    const image = new Image();
    image.src = "data:image/png;base64," + data;
    await image.decode();
    const canvas = document.createElement("canvas");
    canvas.width = image.width;
    canvas.height = image.height;
    const context = canvas.getContext("2d")!;
    context.drawImage(image, 0, 0);
    const pixel = (x: number, y: number) => [...context.getImageData(x, y, 1, 1).data].slice(0, 3);
    context.fillStyle = color;
    context.fillRect(0, 0, 1, 1);
    const target = pixel(0, 0);
    const samples = (dx: number, dy: number) => [1, 2, 3, 4].map(distance => {
      const x = image.width / 2 + dx * ((image.width - 10) / 2 + distance - 0.5);
      const y = image.height / 2 + dy * ((image.height - 10) / 2 + distance - 0.5);
      return pixel(x, y).every((channel, i) => Math.abs(channel - target[i]!) < 25) ? "1" : "0";
    }).join("");
    return [samples(0, -1), samples(1, 0), samples(0, 1), samples(-1, 0)];
  }, { data: image.toString("base64"), color });
  return { name, width, height, outline, offset, color, edges };
}

for (const uiSize of [12, 14]) test(`Tab reveals all four edges of Send and Stop at UI ${uiSize}`, async ({ page, installScenarioPageIpc }) => {
  const session = agentSessionFixture({ id: "session:running", projectId: "project:evidence-long", adapter: "codex",
    model: "model", status: "connected", title: "Running discussion", trigger: "changesNewSession" });
  const turn = agentTurnFixture({ id: "turn:active", sessionId: session.id, eventId: "answer", status: "running", phase: "streaming" });
  await installScenarioPageIpc(page, ({ session, turn, intents, snapshot, appearance }) => {
    localStorage.setItem("sdable.locale", "en-US");
    localStorage.setItem("sdable.appearance.v1", JSON.stringify(appearance));
    window.scenarioPageIpc.respond("scenario", (command, args, fallback) => {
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
      if (command === "read_session_realtime_snapshot") return { ...snapshot, sessionId: args.sessionId ?? null,
        changeId: args.changeId ?? null, activity: [{ sessionId: session.id, active: true }] };
      if (command === "get_project_session_page") return { sessions: [{ session }], activeSessionIds: [session.id], nextCursor: null };
      if (command === "get_session_navigation_projection") return { session, activeTurn: true, eventCount: 1, unreadCount: 0, sessionViews: [] };
      if (command === "list_agent_turns") return args.sessionId === session.id ? [turn] : [];
      if (command === "mark_agent_session_read") return session;
      if (command === "get_agent_interaction" || command === "get_agent_permission_attention" || command === "read_empty_initiatives") return [];
      if (command === "list_agent_events") return { hasMore: false, beforeCursor: null, historySnapshotGeneration: 1, history: { kind: "loaded" },
        governanceEvents: [], governanceReadThroughSequence: null,
        messages: [{ eventId: "first", sequence: 1, kind: "userMessage", source: "human", content: "Work in progress", parts: [] }] };
      return fallback(command, args);
    });
  }, { session, turn, intents: intentFixture(), snapshot: sessionRealtimeSnapshot(), appearance: { ...defaultAppearance(), uiSize } });
  await page.goto(`${inject("uiApplicationUrl")}?scenario=evidence-long`);
  await page.locator(".chat-rail-new-session").click();
  const input = page.locator(".assistant-composer textarea");
  await expect(input).toHaveCSS("font-size", (uiSize + 4) + "px");
  await input.fill("Ready to send");
  const send = await focusRing(page, "Send");
  await page.locator("[data-conversations-trigger]").click();
  await page.locator(".global-work-item").filter({ hasText: "Running discussion" }).click();
  await expect(page.locator(".desk-drawer")).toBeHidden();
  await expect(input).toHaveValue("");
  const stop = await focusRing(page, "Stop");
  console.log("Tab focus, pixels 1–4 outward from top/right/bottom/left", { uiSize, send, stop });
  for (const sample of [send, stop]) {
    expect(sample).toMatchObject({ width: 28, height: 28, outline: "2px solid", offset: "2px", edges: ["0011", "0011", "0011", "0011"] });
  }
});
