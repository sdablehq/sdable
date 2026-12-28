import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { emit } from "@tauri-apps/api/event";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { ComposerNotice } from "./AgentConnectionNotice";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { agentTurnFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import "../../styles/app.scss";
import "../../components/preview/previewConversation.scss";
import "../../styles/button-surfaces.scss";

afterEach(async () => { await cleanup(); clearMocks(); });

for (const action of ["answer", "skip", "cancel", "completed", "stopped"] as const) test(`通用 Modal ${action} 后解除锁定并保留原输入与附件`, async () => {
  const projectId = `composer-lifecycle-${action}`, sessionId = `session-${action}`;
  let requests: AgentInteractionRequest[] = [];
  let fail = true;
  let sequence = 0;
  const responses: Array<Record<string, unknown>> = [];
  mockIPC(async (command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId, interactions: requests, sequence });
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "process_session_interaction") {
      responses.push(args as Record<string, unknown>);
      if (fail) throw new Error("保存回答失败");
      requests = requests.map(request => ({ ...request, processed: true, revision: 2 }));
      return { processed: true, sourceSessionId: sessionId, event: null, continuation: null };
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  workspaceStore.editComposerDrafts(projectId, drafts => ({ ...drafts, [sessionId]: "原草稿" }));
  const thread = (phase: "running" | "completed" | "stopped" | "next", withNotice = false) => {
    const running = phase === "running" || phase === "next";
    const turn = agentTurnFixture({ id: phase === "next" ? "new-turn" : "original-turn", sessionId, eventId: phase === "next" ? "assistant:new" : "assistant:original",
      status: running ? "running" : phase === "stopped" ? "interrupted" : "completed", phase: running ? "streaming" : "terminal" });
    return <AssistantThread {...assistantThreadFixtureProps({ projectId, sessionId,
      composerNotice: withNotice ? <ComposerNotice title="需要认证" /> : null,
      composerIdentity: projectId, composerKey: sessionId, turns: [turn], isRunning: running,
      initializationState: "ready", agent: "codex", agents: [{ id: "codex", name: "Codex" }], requestApprovalLabel: "请求批准",
      models: [{ id: "test", name: "GPT-6.3 Astra", inputModalities: ["text", "image"], imageInput: { accepted: true, reason: null }, description: null,
        isDefault: true, defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] }],
      model: "test", modelSelectionEnabled: true, permissionModes: ["requestApproval"], onSend: vi.fn() })}/>;
  };
  const { container: host, rerender } = await render(thread("running"));
  const composer = host.querySelector<HTMLFormElement>(".assistant-composer")!;
  const draft = composer.querySelector<HTMLTextAreaElement>("textarea")!;
  expect(draft.value).toBe("原草稿");
  const filePicker = vi.spyOn(HTMLInputElement.prototype, "click").mockImplementation(() => {});
  composer.querySelector<HTMLButtonElement>('[aria-label="attachmentLabel"]')!.click();
  const fileInput = document.querySelector<HTMLInputElement>('input[type="file"]')!;
  const png = Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+aL9sAAAAASUVORK5CYII="), char => char.charCodeAt(0));
  try { await page.elementLocator(fileInput).upload(new File([png], "draft.png", { type: "image/png" })); }
  finally { filePicker.mockRestore(); }
  await vi.waitFor(() => expect(composer.querySelector(".assistant-composer__attachment")).not.toBeNull());
  const attachment = composer.querySelector(".assistant-composer__attachment");
  requests = [{ requestId: `question-${action}`, projectId, sessionId, turnId: "original-turn", revision: 1,
    presentation: "modal", processed: false, payload: { kind: "questions", arguments: { questions: [{ id: "q1", header: "问题",
      question: "如何继续？", options: [{ label: "继续", description: "采用当前方案" }, { label: "暂停", description: "稍后处理" }] }] } } }];
  window.dispatchEvent(new Event("focus"));
  await vi.waitFor(() => expect(composer.inert).toBe(true));
  const extension = host.querySelector<HTMLElement>(".assistant-input-stack__extension")!;
  const answer = extension.querySelector<HTMLTextAreaElement>("textarea")!;
  await userEvent.fill(answer, "保留回答");
  if (action === "answer") {
    await rerender(thread("running", true));
    expect(host.querySelectorAll(".assistant-input-stack__extension")).toHaveLength(1);
    expect(extension.querySelector(".agent-connection-notice")?.textContent).toBe("需要认证");
    const panel = extension.querySelector<HTMLElement>(".agent-interaction-panel")!;
    expect(getComputedStyle(panel).borderTopWidth).toBe("0px");
    expect(getComputedStyle(panel).boxShadow).toBe("none");
    expect(composer.inert).toBe(true);
    host.dataset.theme = "dark";
    expect(getComputedStyle(extension).boxShadow).toBe(getComputedStyle(composer).boxShadow);
    expect(getComputedStyle(extension).backgroundColor).toBe(getComputedStyle(composer).backgroundColor);
    await Promise.all(extension.getAnimations().map(animation => animation.finished));
    if (import.meta.env.VITE_CAPTURE_COMPOSER) await page.screenshot({
      element: host.querySelector<HTMLElement>(".assistant-thread__input-area")!,
      path: "../../../../../.test-results/composer-extension-question.png",
    });
    delete host.dataset.theme;
    await rerender(thread("running"));
    expect(extension.querySelector(".agent-connection-notice")).toBeNull();
    expect(extension.querySelector("textarea")).toBe(answer);
    expect(answer.value).toBe("保留回答");
  }
  if (action === "completed" || action === "stopped") {
    await rerender(thread(action));
    sequence = 1;
    await emit("sdable-session-realtime", {
      epoch: "fixture-epoch", sequence, kind: "interaction", projectId, sessionId,
      changeId: null, entityId: requests[0]!.requestId, payload: requests[0],
    });
    expect(composer.inert).toBe(true);
    expect(answer.value).toBe("保留回答");
    await rerender(thread("next"));
    window.dispatchEvent(new Event("focus"));
    await vi.waitFor(() => expect(host!.querySelector(".agent-interaction-panel")).not.toBeNull());
    expect(responses).toHaveLength(0);
  }
  if (action === "skip" || action === "cancel") {
    if (action === "cancel") { answer.focus(); await userEvent.keyboard("{Escape}"); }
    else await userEvent.click([...extension.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "跳过")!);
    await vi.waitFor(() => expect(composer.inert).toBe(false));
    expect(responses).toHaveLength(0);
    await userEvent.click([...extension.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent?.startsWith("回答问题"))!);
    await vi.waitFor(() => expect(composer.inert).toBe(true));
    expect(extension.querySelector<HTMLTextAreaElement>("textarea")!.value).toBe("保留回答");
  }
  expect(responses).toHaveLength(0);
  expect(extension.textContent).not.toContain("处理并继续");
  const submit = async () => {
    await userEvent.click([...extension.querySelectorAll<HTMLButtonElement>("button")].find(button => button.textContent === "发送")!);
  };
  await submit();
  await vi.waitFor(() => expect(responses).toHaveLength(1));
  await vi.waitFor(() => expect(extension.textContent).toContain("保存回答失败"));
  expect(extension.querySelector<HTMLTextAreaElement>("textarea")!.value).toBe("保留回答"); expect(composer.inert).toBe(true);
  fail = false;
  await submit();
  await vi.waitFor(() => expect(composer.inert).toBe(false));
  expect(responses).toHaveLength(2);
  expect(responses[1]).toMatchObject({ requestId: `question-${action}`, continueSession: false,
    response: { cancelled: false, answers: { q1: { answers: ["保留回答"] } } } });
  expect(host.querySelector(".assistant-composer")).toBe(composer);
  expect(composer.querySelector("textarea")).toBe(draft); expect(draft.value).toBe("原草稿");
  expect(composer.querySelector(".assistant-composer__attachment")).toBe(attachment);
});

test("会话输入有独立的阅读宽度，预览内长模型名与其他控件始终同排", async () => {
  const modelName = "A long model name with a provider and reasoning level";
  const { container } = await render(
    <div className="chat-workspace" style={{ width: 1700, height: 620 }}>
      <AssistantThread {...assistantThreadFixtureProps({
        composerIdentity: "layout", composerKey: "layout", agents: [{ id: "codex", name: "Codex" }],
        permissionModes: ["requestApproval", "fullAccess"], initializationState: "ready", agent: "codex",
        model: "long", modelLabel: "Model", models: [{ id: "long", name: modelName, inputModalities: ["text", "image"],
          imageInput: { accepted: true, reason: null }, description: null, isDefault: true,
          defaultReasoningEffort: null, supportedReasoningEfforts: [], defaultServiceTier: null, supportedServiceTiers: [] }],
        modelSelectionEnabled: true, onSend: vi.fn(),
      })} />
    </div>,
  );
  const chat = container.querySelector<HTMLElement>(".chat-workspace")!;
  const composer = chat.querySelector<HTMLElement>(".assistant-composer")!;
  expect(composer.offsetWidth).toBe(840);
  expect(chat.querySelector(".assistant-thread__viewport")!.clientWidth).toBeGreaterThan(840);
  container.classList.add("work-pair__content");
  for (const width of [404, 350, 310]) {
    chat.style.width = width + "px";
    const box = composer.getBoundingClientRect();
    const buttons = Array.from(composer.querySelectorAll("button")).filter(b => b.offsetWidth > 0);
    const send = composer.querySelector(".assistant-composer__send")!.getBoundingClientRect();
    expect(composer.querySelector(".agent-model-selection__trigger")?.getAttribute("title")).toContain(modelName);
    for (const selector of [".agent-selection button", ".agent-permission-selection button", ".agent-model-selection__trigger"]) {
      expect(composer.querySelector(selector)?.clientWidth, selector).toBeGreaterThan(16);
    }
    for (const button of buttons.filter(b => b.closest(".assistant-composer__toolbar"))) {
      const rect = button.getBoundingClientRect();
      expect(Math.abs(rect.top + rect.height / 2 - send.top - send.height / 2), button.className).toBeLessThan(5);
      expect(rect.right, button.className).toBeLessThanOrEqual(box.right + 1);
      expect(rect.left, button.className).toBeGreaterThanOrEqual(box.left - 1);
    }
  }
});
