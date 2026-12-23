import { afterEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import type { CheckItem } from "../../types/checks";
import { ExecutionUnreadyDialog } from "./ExecutionUnreadyDialog";
import "../../styles/app.scss";
import "../../styles/button-surfaces.scss";

const zh = locales["zh-CN"];
const en = locales["en-US"];
afterEach(cleanup);

test("只读启动检查滚到底仍只有右上角 12px 的关闭入口，不执行修订或设置", async () => {
  await page.viewport(360, 360);
  const onClose = vi.fn(), onOpenSettings = vi.fn(), onOpenDefinition = vi.fn();
  const check: CheckItem = {
    id: "draftOpenSpec", title: zh.draftOpenSpecTitle,
    state: { status: "settled", conclusion: { kind: "failed", error: {
      code: 40001, message: "Validation failed", data: { technicalDetail: "diagnostic output\n".repeat(80) },
    } } },
  };
  await render(<ExecutionUnreadyDialog components={[]} checks={[check]} t={zh} changeTitle={"长标题".repeat(80)}
    onClose={onClose} onOpenSettings={onOpenSettings} onOpenDefinition={onOpenDefinition} />);
  const card = document.querySelector<HTMLElement>(".dialog-layer > .confirmation-card")!;
  const closes = Array.from(card.querySelectorAll("button")).filter(button =>
    (button.getAttribute("aria-label") ?? button.textContent) === zh.close);
  expect(closes).toHaveLength(1);
  const close = closes[0]!;
  expect(close.getAttribute("aria-label")).toBe(zh.close);
  const body = card.querySelector<HTMLElement>(".dialog-reading-body")!;
  await userEvent.click(body.querySelector<HTMLButtonElement>('[data-status="failed"] button')!);
  expect(body.querySelector(".error-projection")?.textContent).toContain("40001");
  body.scrollTop = body.scrollHeight;
  expect(body.scrollTop).toBeGreaterThan(0);
  expect(card.scrollHeight).toBe(card.clientHeight);
  const bounds = card.getBoundingClientRect(), button = close.getBoundingClientRect();
  expect(button.top - bounds.top).toBeCloseTo(12);
  expect(bounds.right - button.right).toBeCloseTo(12);
  expect(close.contains(document.elementFromPoint(button.x + button.width / 2, button.y + button.height / 2))).toBe(true);
  await userEvent.click(close);
  expect(onClose).toHaveBeenCalledOnce();
  expect(onOpenDefinition).not.toHaveBeenCalled();
  expect(onOpenSettings).not.toHaveBeenCalled();
});

test("草稿检查阻塞仅在可修订时提供打开定义的动作", async () => {
  const onClose = vi.fn(), onOpenSettings = vi.fn(), onOpenDefinition = vi.fn();
  const check: CheckItem = {
    id: "draftOpenSpec", title: en.draftOpenSpecTitle,
    state: { status: "settled", conclusion: { kind: "blocked",
      reason: { code: "definitionNeedsRevision", message: "Update proposal", details: [] } } },
  };
  const props = { components: [], checks: [check], t: en, onClose, onOpenSettings };
  const view = await render(<ExecutionUnreadyDialog {...props} />);
  expect(document.querySelector(".confirmation-actions")).toBeNull();
  await view.rerender(<ExecutionUnreadyDialog {...props} onOpenDefinition={onOpenDefinition} />);
  await userEvent.click(page.getByRole("button", { name: en.draftOpenSpecOpenDefinition, exact: true }));
  expect(onOpenDefinition).toHaveBeenCalledOnce();
  expect(onClose).not.toHaveBeenCalled();
  expect(onOpenSettings).not.toHaveBeenCalled();
});

function executorCheck(id: "executorWaiting" | "executorNeedsAction", message: string): CheckItem {
  return {
    id,
    title: message,
    state: {
      status: "settled",
      conclusion: {
        kind: "blocked",
        reason: { code: id, message, details: [] },
      },
    },
  };
}

test("启动操作回执以可见标题和原因显示等待执行者", async () => {
  const openSettings = vi.fn();
  const close = vi.fn();
  await render(
    <ExecutionUnreadyDialog
      checks={[executorCheck("executorWaiting", "等待执行者就绪")]}
      components={[]}
      t={zh}
      onClose={close}
      onOpenSettings={openSettings}
    />,
  );
  expect(document.body.textContent).toContain(zh.workRoundExecutorWaiting);
  expect(document.body.textContent).toContain(zh.executorWaitingReason);
  const actions = document.querySelectorAll<HTMLButtonElement>(".confirmation-actions button");
  expect(Array.from(actions, button => button.textContent)).toEqual([zh.cancel, zh.executionUnreadyOpenSettings]);
  await userEvent.click(actions[0]!);
  expect(close).toHaveBeenCalledOnce();
  expect(openSettings).not.toHaveBeenCalled();
  await userEvent.click(actions[1]!);
  expect(openSettings).toHaveBeenCalledTimes(1);
  expect(close).toHaveBeenCalledOnce();
});

test("启动操作回执按当前语言显示执行者需要处理", async () => {
  await render(
    <ExecutionUnreadyDialog
      checks={[executorCheck("executorNeedsAction", "执行者需要处理")]}
      components={[]}
      t={en}
      onClose={() => {}}
      onOpenSettings={() => {}}
    />,
  );
  expect(document.body.textContent).toContain(en.workRoundExecutorNeedsAction);
  expect(document.body.textContent).toContain(en.executorNeedsActionReason);
  expect(document.body.textContent).not.toContain(en.acceptCheckReasonUnavailable);
});
