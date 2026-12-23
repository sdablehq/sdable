import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { AgentHistoryStatus } from "./AgentHistoryStatus";
import type { SessionEvent } from "../../types/session";
import { AppResponseError } from "../../lib/errors";

afterEach(async () => {
  await cleanup();
  vi.restoreAllMocks();
});

test("占用只显示原操作的读取重试，复制保留源诊断，成功后撤下提示", async () => {
  const retry = vi.fn();
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  const error = new AppResponseError({ code: 30101, message: "Provider rejection", data: {
    errorId: "source-occupied", sessionAccessBlocked: { reason: "inUse" }, reportable: false, context: { agentSessionAccess: { reason: "inUse" },
      acp: { providerSessionId: "original-provider", method: "session/load", rpcError: { code: -32603, message: "raw rejection" } } },
  } });
  const status = (loaded: boolean, locale: "zh-CN" | "en-US" = "zh-CN") => <AgentHistoryStatus
    history={loaded ? { kind: "loaded" } : { kind: "unavailable", reason: "Provider rejection", retryable: true }}
    readError={loaded ? null : error} governanceEvents={[]} locale={locale} onRetry={retry} />;
  const { container: host, rerender } = await render(status(false));
  expect(host.textContent).toContain("其他运行实例占用");
  expect(retry).not.toHaveBeenCalled();
  const button = [...host.querySelectorAll("button")].find(button => button.textContent === "重试读取")!;
  await userEvent.click(button);
  expect(retry).toHaveBeenCalledTimes(1);
  const copy = [...host.querySelectorAll("button")].find(button => button.getAttribute("aria-label")?.includes("复制报错信息"))!;
  await userEvent.click(copy);
  await vi.waitFor(() => expect(copied).toHaveBeenCalled());
  expect(copied.mock.calls[0]?.[0]).toContain("source-occupied");
  expect(copied.mock.calls[0]?.[0]).toContain("original-provider");
  await rerender(status(false, "en-US"));
  expect(host.textContent).toContain("Retry reading");
  expect(retry).toHaveBeenCalledTimes(1);
  await rerender(status(true));
  expect(host.textContent).toBe("");
});

test("相同 Provider 文本没有 Host 分类时仍显示普通故障", async () => {
  const { container: host } = await render(<AgentHistoryStatus history={{ kind: "unavailable", reason: "session is in use", retryable: true }}
    readError={new AppResponseError({ code: 30101, message: "session is in use", data: null })}
    governanceEvents={[]} locale="zh-CN" onRetry={vi.fn()} />);
  expect(host.textContent).toContain("暂时无法读取 Agent 历史");
  expect(host.textContent).not.toContain("会话被占用");
});

test("未定位的原生取消只在原结果详情展示", async () => {
  const body = "Human cancelled this permission interaction.";
  const event: SessionEvent = { eventId: "user-input:permission", sequence: 1, kind: "systemNotice", source: "sdable", content: "权限响应",
    parts: [{ id: "receipt", kind: "text", status: "complete", text: body, arguments: JSON.stringify({ permissionOutcome: "cancelled" }),
      argumentsTruncated: false, toolName: null, result: null, resultTruncated: false, actionExecutionId: null }] };
  const { container } = await render(<AgentHistoryStatus history={{ kind: "loaded" }} governanceEvents={[event]} locale="zh-CN" onRetry={vi.fn()} />);
  await userEvent.click(container.querySelector("summary")!);
  expect(container.querySelector(".assistant-message__user-bubble")).toBeNull();
  await userEvent.hover(page.getByRole("group", { name: "原交互结果详情" }));
  await vi.waitFor(() => expect(page.getByRole("tooltip").element().querySelector("pre")?.textContent).toBe(body));
});

test("本机只有部分消息时保留阅读面，只在用户要求后补齐", async () => {
  const retry = vi.fn();
  const { container } = await render(<AgentHistoryStatus history={{ kind: "partial" }} governanceEvents={[]} locale="zh-CN" onRetry={retry} />);
  expect(container.textContent).toContain("已显示保存在本机的消息");
  expect(retry).not.toHaveBeenCalled();
  await userEvent.click(page.getByRole("button", { name: "读取早期记录" }));
  expect(retry).toHaveBeenCalledTimes(1);
});
