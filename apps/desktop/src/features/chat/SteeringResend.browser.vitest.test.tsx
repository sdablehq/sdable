import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { projectScopes, type SessionMessageInput, type SessionMessageQueue } from "../../lib/desktop";
import { publishSessionQueue, retainSubmissionFeedback } from "../../state/project/sessionQueue";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import "../../styles/app.scss";
import "../../styles/appearance.scss";
import "../../styles/button-surfaces.scss";

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact(); host = undefined; clearMocks(); });

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>(done => { resolve = done; });
  return { promise, resolve };
}

const sessionId = "resend-session";
const composerKey = "resend-input";
const turnId = "turn:uncertain";
const input: SessionMessageInput = {
  content: "保留这条跟进\n第二行", images: [], model: "model", reasoningEffort: null,
  serviceTier: null, outputLocale: "zh-CN", permissionMode: "requestApproval",
};

function uncertainQueue(): SessionMessageQueue {
  return {
    paused: true, pauseReason: "uncertain", error: "投递结果未知",
    messages: [{ turnId, revision: 4, state: "uncertain", input }],
  };
}

test("普通跟进结果未知时在原气泡左侧常显刷新图标，点击只重发一次", async () => {
  const projectId = "resend-project-once";
  const receipt = deferred<void>();
  const calls: unknown[] = [];
  let queue = uncertainQueue();
  mockIPC(async (command, args) => {
    if (command === "resend_session_message") {
      calls.push(args);
      return receipt.promise.then(() => {
        queue = { paused: false, pauseReason: null, error: null,
          messages: [{ ...queue.messages[0]!, revision: 5, state: "pending" }] };
        return null;
      });
    }
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "read_session_realtime_snapshot") return {
      epoch: "test", sequence: 0, sessionId, changeId: null,
      queues: [{ sessionId, queue, steering: { supported: false, available: false }, retryTurnId: null }],
      interactions: [], permissionAttention: [], connectionStates: {},
    };
    return null;
  }, { shouldMockEvents: true });

  const project = projectScopes.scope(projectId);
  retainSubmissionFeedback(project, sessionId, { turnId, input, phase: "accepted", error: null, timeline: true, steering: true });
  publishSessionQueue(project, sessionId, queue);
  workspaceStore.editComposerDrafts(projectId, { [composerKey]: "当前草稿" });
  host = document.body.appendChild(document.createElement("div"));
  host.style.width = "320px";
  host.style.height = "420px";
  const view = await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    projectId, sessionId, composerKey, readOnly: false, events: [],
  })} />, { container: host });

  const resend = await vi.waitFor(() => {
    const button = host!.querySelector<HTMLButtonElement>(".assistant-message__user-resend");
    expect(button).not.toBeNull();
    return button!;
  });
  expect(resend.getAttribute("aria-label")).toBe("重新发送这条消息");
  expect(resend.textContent).toBe("");
  expect(getComputedStyle(resend).opacity).toBe("1");

  const bubble = [...host!.querySelectorAll<HTMLElement>(".assistant-message__user-bubble")]
    .find(node => node.textContent?.includes("保留这条跟进"))!;
  const resendRect = resend.getBoundingClientRect();
  const bubbleRect = bubble.getBoundingClientRect();
  expect(resendRect.right).toBeLessThanOrEqual(bubbleRect.left);
  expect(resendRect.width).toBeGreaterThanOrEqual(28);
  const markdownAction = bubble.querySelector<HTMLElement>(".assistant-message__user-preview-action");
  expect(markdownAction).not.toBeNull();
  expect(resendRect.right).toBeLessThanOrEqual(markdownAction!.getBoundingClientRect().left);

  resend.focus();
  await userEvent.keyboard("{Enter}");
  await vi.waitUntil(() => calls.length === 1);
  expect(calls[0]).toEqual({ sessionId, turnId, revision: 4 });
  expect(resend.hasAttribute("disabled")).toBe(true);
  await userEvent.keyboard("{Enter}");
  expect(calls).toHaveLength(1);
  expect(workspaceStore.store.getState().projects[projectId]?.composerDrafts[composerKey]).toBe("当前草稿");

  receipt.resolve();
  await vi.waitFor(() => expect(host!.querySelector(".assistant-message__user-resend")).toBeNull());
  expect(host!.querySelectorAll(".session-message-queue__body").length).toBe(1);
  expect([...host!.querySelectorAll<HTMLElement>(".assistant-message__user-bubble")]
    .filter(node => node.textContent?.includes("保留这条跟进"))).toHaveLength(0);
  await view.unmount();
});

test("明确未接纳时刷新图标恢复可用，原气泡保持唯一", async () => {
  const projectId = "resend-project-rejected";
  let calls = 0;
  mockIPC(async (command, args) => {
    if (command === "resend_session_message") {
      calls += 1;
      expect(args).toEqual({ sessionId, turnId, revision: 4 });
      throw { code: 30534, data: null, message: "resend failed" };
    }
    if (command === "get_agent_interaction" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "read_session_realtime_snapshot") return {
      epoch: "test", sequence: 0, sessionId, changeId: null,
      queues: [{ sessionId, queue: uncertainQueue(), steering: { supported: false, available: false }, retryTurnId: null }],
      interactions: [], permissionAttention: [], connectionStates: {},
    };
    return null;
  }, { shouldMockEvents: true });

  const project = projectScopes.scope(projectId);
  retainSubmissionFeedback(project, sessionId, { turnId, input, phase: "accepted", error: null, timeline: true, steering: true });
  publishSessionQueue(project, sessionId, uncertainQueue());
  host = document.body.appendChild(document.createElement("div"));
  host.style.height = "420px";
  const view = await renderReact(<AssistantThread {...assistantThreadFixtureProps({
    projectId, sessionId, composerKey, readOnly: false, events: [],
  })} />, { container: host });

  const resend = await vi.waitFor(() => {
    const button = host!.querySelector<HTMLButtonElement>(".assistant-message__user-resend");
    expect(button).not.toBeNull();
    return button!;
  });
  await userEvent.click(resend);
  await vi.waitFor(() => expect(resend.hasAttribute("disabled")).toBe(false));
  expect(calls).toBe(1);
  expect([...host!.querySelectorAll<HTMLElement>(".assistant-message__user-bubble")]
    .filter(node => node.textContent?.includes("保留这条跟进"))).toHaveLength(1);
  await view.unmount();
});
