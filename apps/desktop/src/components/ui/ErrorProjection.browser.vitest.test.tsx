import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { ErrorProjection } from "./ErrorProjection";
import { ErrorNotifications } from "./ErrorNotifications";
import { AppResponseError, errorPresentation, formatActionError, toAppResponseError } from "../../lib/errors";
import { reportError, dismissError } from "../../lib/errorReporting";
import { copyText } from "../../lib/clipboard";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

vi.mock("../../lib/clipboard", () => ({ copyText: vi.fn().mockResolvedValue(undefined) }));
const host = document.body.appendChild(document.createElement("div"));
beforeEach(() => { document.body.append(host);  });
afterEach(async () => { await cleanupReact(); host.removeAttribute("style"); vi.clearAllMocks(); });
const failure = () => new AppResponseError({ code: 30003, message: "Codex encountered an internal error.", data: {
  module: "session", scenario: "agentTurnFailed", errorId: crypto.randomUUID(),
  technicalDetail: "Original report token=abc123456789", sources: [{ message: "original cause" }],
} });

test.each([false, true])("共享组件默认简略，键盘展开来源/状态/指引，收起复制不触发业务动作；Board=%s", async board => {
  const error = failure();
  host.style.width = "360px";
  (await renderReact(<div className={board ? "board-main__feedback-slot board-main__feedback-slot--active" : undefined}><ErrorProjection error={error} locale="zh-CN" compact={board} /></div>, { container: host! }));
  const details = host.querySelector("details")!;
  expect(details.open).toBe(false);
  expect(host.querySelector(".error-projection__code")?.textContent).toBe("30003");
  await page.getByRole("button", { name: "复制报错信息", exact: true }).click();
  const copied = JSON.parse(vi.mocked(copyText).mock.calls[0]![0]);
  expect(copied.errorId).toBe(error.data!.errorId);
  expect(copied.technicalDetail).not.toContain("abc123456789");
  expect(details.open).toBe(false);
  const before = host.querySelector(".error-projection")!.getBoundingClientRect().width;
  details.querySelector("summary")!.focus();
  await userEvent.keyboard("{Enter}");
  expect(details.open).toBe(true);
  await expect.element(page.getByText("session / agentTurnFailed", { exact: true })).toBeVisible();
  await expect.element(page.getByText("你可以怎么做", { exact: true })).toBeVisible();
  expect(host.querySelector(".error-projection__facts")?.textContent).toContain("Agent 回合未完成");
  expect(host.querySelector(".error-projection")!.getBoundingClientRect().width).toBe(before);
  expect(host.querySelectorAll("button")).toHaveLength(1);
  await userEvent.keyboard("{Enter}");
  expect(details.open).toBe(false);
});

test("文字诊断不猜测来源；结果未知在结构化与格式化入口保持一致", async () => {
  (await renderReact(<ErrorProjection error="Codex snapshot timed out" locale="en-US" />, { container: host! }));
  await page.getByText("View details", { exact: true }).click();
  await expect.element(page.getByText("Source not supplied", { exact: true })).toBeVisible();
  expect(host.querySelector(".error-projection__code")).toBeNull();
  expect(host.textContent).not.toMatch(/still running|retrying|Codex ·/);
  const error = toAppResponseError(new Error("transport lost"), "Unknown result");
  const formatted = formatActionError(error, "Unknown result", "en-US");
  expect(errorPresentation(error, "Unknown result").executionOutcome).toBe("unconfirmed");
  expect(errorPresentation(formatted, "Unknown result").executionOutcome).toBe("unconfirmed");
  (await renderReact(<ErrorProjection error={formatted} locale="en-US" />, { container: host! }));
  await expect.element(page.getByText("Execution outcome unconfirmed").first()).toBeVisible();
  expect(host.textContent).toContain("Check the task’s current state and result");
});

test("复制失败保留原诊断并允许手动复制和再次复制", async () => {
  vi.mocked(copyText).mockRejectedValueOnce(new Error("denied"));
  (await renderReact(<ErrorProjection error={failure()} locale="zh-CN" />, { container: host! }));
  await page.getByRole("button", { name: "复制报错信息", exact: true }).click();
  await expect.element(page.getByRole("textbox", { name: "报错诊断信息" })).toBeVisible();
  expect(host.querySelector("details")!.open).toBe(false);
  await page.getByRole("button", { name: "复制报错信息", exact: true }).click();
  await expect.element(page.getByRole("button", { name: "已复制", exact: true })).toBeVisible();
  expect(vi.mocked(copyText).mock.calls[0]![0]).toBe(vi.mocked(copyText).mock.calls[1]![0]);
});

test.each(["light", "dark"])("实际 Toast 保留固定宽度、限高详情和关闭语义：%s", async theme => {
  document.documentElement.dataset.theme = theme;
  (await renderReact(<ErrorNotifications><span>Application</span></ErrorNotifications>, { container: host! }));
  const error = failure();
  error.data!.technicalDetail = "long diagnostic ".repeat(1000);
  const id = reportError(error, { locale: "zh-CN" });
  try {
    await expect.element(page.getByRole("button", { name: "关闭错误提示" })).toBeVisible();
    const toast = document.querySelector<HTMLElement>(".error-notification")!;
    const width = toast.getBoundingClientRect().width;
    expect(width).toBeLessThanOrEqual(440);
    expect(toast.querySelector("details")!.open).toBe(false);
    await page.getByText("查看详情", { exact: true }).click();
    expect(toast.getBoundingClientRect().width).toBe(width);
    const body = toast.querySelector<HTMLElement>(".error-projection__detail-body")!;
    expect(body.getBoundingClientRect().height).toBeLessThanOrEqual(Math.min(360, innerHeight * .45) + 1);
    expect(body.scrollHeight).toBeGreaterThan(body.clientHeight);
    expect(toast.querySelectorAll("button")).toHaveLength(2);
    await page.getByText("收起详情", { exact: true }).click();
    expect(toast.querySelector("details")!.open).toBe(false);
    await page.getByRole("button", { name: "关闭错误提示" }).click();
    await expect.element(page.getByRole("button", { name: "关闭错误提示" })).not.toBeInTheDocument();
  } finally { dismissError(id); delete document.documentElement.dataset.theme; }
});
