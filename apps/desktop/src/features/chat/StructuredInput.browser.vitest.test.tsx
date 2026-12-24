import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentModelFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import { projectScopes, type SessionMessageQueue } from "../../lib/desktop";
import { publishSessionQueue } from "../../state/project/sessionQueue";
import { inputFields, type AnnotationBlock } from "../../types/structuredInput";
import { AssistantThread } from "./AssistantThread";
import "../../styles/app.scss";

afterEach(async () => {
  await cleanup();
  clearMocks();
});

const block: AnnotationBlock = {
  type: "annotation",
  mode: "quote",
  target: {
    experiment: "trial",
    revision: 6,
    workspaceRevision: 4,
    title: "官网首页",
    entry: "index.html",
    format: "web",
  },
  notes: [
    {
      id: "one",
      text: "调整字号",
      screen: { width: 800, height: 600 },
      scene: "800 × 600",
      locator: "scroll(0, 0) · div:nth-child(1)",
      capture: { entry: "index.html", capturedAt: 1, area: { x: 45, y: 32, width: 100, height: 22 } },
    },
  ],
};
const sessionId = "session";
const composerKey = "session:key";
const send = () => page.getByRole("button", { name: "sendLabel" });

async function mount(projectId: string, history = false, message = "") {
  const onSend = vi.fn().mockResolvedValue({ kind: "accepted" });
  const input = {
    ...inputFields(message, [block]),
    content: "",
    images: [],
    model: "model",
    reasoningEffort: null,
    serviceTier: null,
    outputLocale: "zh-CN" as const,
    permissionMode: "requestApproval" as const,
  };
  const queue: SessionMessageQueue = {
    paused: false,
    error: null,
    messages: history ? [{ turnId: "turn:a", transcriptSequence: 1, state: "dispatched", revision: 1, input }] : [],
  };
  mockIPC(
    async (command) => {
      if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId, queue });
      if (command === "list_session_messages") return queue;
      if (command === "get_projection_invalidation_revision") return 1;
      return [];
    },
    { shouldMockEvents: true },
  );
  publishSessionQueue(projectScopes.scope(projectId), sessionId, queue);
  if (!history) workspaceStore.editComposerBlocks(projectId, composerKey, () => [block]);
  await render(
    <AssistantThread
      {...assistantThreadFixtureProps({
        projectId,
        sessionId,
        composerKey,
        composerIdentity: projectId,
        agent: "test",
        model: "model",
        initializationState: "ready",
        modelSelectionEnabled: true,
        permissionModes: ["requestApproval"],
        models: [agentModelFixture({ id: "model", name: "Model" })],
        onSend,
        events: history
          ? [
              {
                eventId: "user:turn:a",
                sequence: 1,
                source: "composer",
                kind: "userMessage",
                content: message ? message + "\n\n<annotations>agent transport</annotations>" : "调整字号",
                parts: [],
              },
            ]
          : [],
      })}
    />,
  );
  return onSend;
}

test("removing a reference leaves text intact, and mixed input sends the original text separately", async () => {
  const id = "structured-composer";
  const onSend = await mount(id);
  const text = page.getByRole("textbox");
  await expect.element(text).toHaveValue("");
  await text.fill("先看看");
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({
      element: document.querySelector(".assistant-composer")!,
      path: "../../../../../.test-results/annotation-composer.png",
    });
  await page.getByRole("button", { name: "移除批注引用 · 官网首页" }).click();
  await expect.element(text).toHaveValue("先看看");
  expect(document.querySelector(".chat-annotation")).toBeNull();
  workspaceStore.editComposerBlocks(id, composerKey, () => [block]);
  await expect.element(page.getByText("调整字号")).toBeVisible();
  await send().click();
  await expect.poll(() => onSend.mock.calls.length).toBe(1);
  expect(onSend.mock.calls[0]).toEqual(["先看看", [], expect.anything(), [], [block]]);
  await expect.poll(() => document.querySelector(".chat-annotation")).toBeNull();
});

test("a quote alone can be sent, survives rejection and clears after acceptance", async () => {
  const onSend = await mount("structured-only");
  onSend.mockResolvedValueOnce({ kind: "admission-failed" });
  await send().click();
  await expect.element(page.getByText("调整字号")).toBeVisible();
  await send().click();
  await expect.poll(() => onSend.mock.calls.length).toBe(2);
  expect(onSend.mock.calls[1]).toEqual(["", [], expect.anything(), [], [block]]);
  await expect.poll(() => document.querySelector(".chat-annotation")).toBeNull();
});

test("reopened chat uses persisted blocks once after the queue clears text", async () => {
  await mount("structured-history", true);
  await expect.element(page.getByText("官网首页")).toBeVisible();
  const bubble = document.querySelector(".assistant-message__user-content")!;
  expect(bubble.textContent?.split("调整字号")).toHaveLength(2);
  expect(bubble.textContent).toContain("r4");
  await page.getByText(/引用批注/).click();
  await expect.element(page.getByText(/index.html/)).toBeVisible();
  expect(bubble.querySelector("svg rect")).toBeTruthy();
  expect(bubble.querySelector("button")).toBeNull();
  if (import.meta.env.VITE_CAPTURE_EXPLORATION)
    await page.screenshot({
      element: bubble.parentElement!,
      path: "../../../../../.test-results/annotation-history.png",
    });
});

test("mixed history shows the original text and card without the delivery markup", async () => {
  await mount("structured-mixed-history", true, "请先评估工作量");
  await expect.element(page.getByText("官网首页")).toBeVisible();
  const bubble = document.querySelector(".assistant-message__user-content")!;
  expect(bubble.querySelector(".assistant-message__user-source")?.textContent).toBe("请先评估工作量");
  expect(bubble.textContent?.split("调整字号")).toHaveLength(2);
  expect(bubble.textContent).not.toContain("agent transport");
});
