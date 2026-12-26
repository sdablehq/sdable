import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup, render } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { workspaceStore } from "../../state/workspace/workspaceStore";
import "../../styles/app.scss";

afterEach(async () => { await cleanup(); clearMocks(); });

const button = (name: string) => page.getByRole("button", { name, exact: true });

async function fixture(projectId: string) {
  let complete!: (result: object) => void;
  let update!: (event: object) => void;
  const actions: string[] = [];
  const onSend = vi.fn();
  mockIPC(async (command, args) => {
    const request = args as { action: string; events: { onmessage: (event: object) => void } };
    if (command === "start_dictation") {
      update = request.events.onmessage;
      update({ kind: "recording", level: 0.05 });
      return new Promise(resolve => { complete = resolve; });
    }
    if (command === "control_dictation") {
      actions.push(request.action);
      return true;
    }
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(command);
  }, { shouldMockEvents: true });
  workspaceStore.editComposerDrafts(projectId, drafts => ({ ...drafts, prompt: "先检查代码" }));
  const { container, unmount } = await render(<AssistantThread {...assistantThreadFixtureProps({
    projectId, composerIdentity: projectId, composerKey: "prompt", initializationState: "ready",
    modelOnDemand: true, agent: "test", model: "test", modelSelectionEnabled: true,
    permissionModes: ["requestApproval"], onSend,
  })} />);
  const input = container.querySelector<HTMLTextAreaElement>(".assistant-composer textarea")!;
  input.focus();
  input.setSelectionRange(1, 3);
  await button("语音输入").click();
  await expect.element(button("完成听写并插入文字")).toBeVisible();
  return { input, onSend, actions, unmount, complete, update };
}

test("听写替换选区，保留原生撤销，不发送草稿", async () => {
  const { input, onSend, actions, complete } = await fixture("dictation-selection");
  input.focus();
  await userEvent.keyboard("{Enter}");
  await button("完成听写并插入文字").click();
  expect(actions).toEqual(["finish"]);
  expect(input.value).toBe("先检查代码");
  complete({ kind: "text", text: "阅读" });
  await vi.waitFor(() => expect(input.value).toBe("先阅读代码"));
  expect(document.activeElement).toBe(input);
  document.execCommand("undo");
  await vi.waitFor(() => expect(input.value).toBe("先检查代码"));
  expect(onSend).not.toHaveBeenCalled();
});

test("取消后丢弃迟到的转写", async () => {
  const { input, onSend, actions, complete } = await fixture("dictation-cancel");
  await userEvent.keyboard("{Escape}");
  expect(actions).toEqual(["cancel"]);
  complete({ kind: "text", text: "忽略" });
  await expect.element(button("语音输入")).toBeVisible();
  expect(input.value).toBe("先检查代码");
  expect(onSend).not.toHaveBeenCalled();
});

test("对同一段录音重试转写，关闭输入框释放录音", async () => {
  const { input, onSend, actions, update, unmount, complete } = await fixture("dictation-retry");
  await button("完成听写并插入文字").click();
  update({ kind: "retry" });
  await button("重试转写").click();
  expect(actions).toEqual(["finish", "retry"]);
  expect(input.value).toBe("先检查代码");
  await unmount();
  expect(actions).toEqual(["finish", "retry", "cancel"]);
  complete({ kind: "text", text: "忽略" });
  expect(onSend).not.toHaveBeenCalled();
});

test("取消导入仍可下载，安装完成等待用户主动开始听写", async () => {
  const sources: string[] = [];
  const onSend = vi.fn();
  mockIPC(async (command, args) => {
    if (command === "start_dictation") {
      const { source } = args as { source: string };
      sources.push(source);
      return source === "download" ? { kind: "prepared" } : { kind: "setup" };
    }
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(command);
  }, { shouldMockEvents: true });
  await render(<AssistantThread {...assistantThreadFixtureProps({
    projectId: "voice-setup", composerIdentity: "voice-setup", composerKey: "prompt", initializationState: "ready",
    modelOnDemand: true, agent: "test", model: "test", modelSelectionEnabled: true,
    permissionModes: ["requestApproval"], onSend,
  })} />);
  await button("语音输入").click();
  await expect.element(button("下载（811 MiB）")).toBeVisible();
  await button("选择模型文件").click();
  await button("下载（811 MiB）").click();
  await expect.element(button("开始听写")).toBeVisible();
  expect(sources).toEqual(["cached", "import", "download"]);
  await button("取消听写").click();
  await expect.element(button("语音输入")).toBeVisible();
  expect(onSend).not.toHaveBeenCalled();
});
