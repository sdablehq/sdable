import { expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup, render } from "vitest-browser-react/pure";
import { locales } from "../../i18n/locales";
import type { CheckItem } from "../../types/checks";
import { ExecutionUnreadyDialog } from "./ExecutionUnreadyDialog";

const zh = locales["zh-CN"];
const en = locales["en-US"];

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
  await render(
    <ExecutionUnreadyDialog
      checks={[executorCheck("executorWaiting", "等待执行者就绪")]}
      components={[]}
      t={zh}
      onClose={() => {}}
      onOpenSettings={openSettings}
    />,
  );
  expect(document.body.textContent).toContain(zh.workRoundExecutorWaiting);
  expect(document.body.textContent).toContain(zh.executorWaitingReason);
  await userEvent.click(
    [...document.body.querySelectorAll("button")].find((button) =>
      button.textContent?.includes(zh.executionUnreadyOpenSettings),
    )!,
  );
  expect(openSettings).toHaveBeenCalledTimes(1);
  await cleanup();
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
  await cleanup();
});
