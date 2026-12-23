import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/chat-refresh-stability/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
import type { Locator } from "vitest/browser";
const processToggleSelector =
  "button.assistant-process-control[aria-expanded][aria-controls]";
async function controlledProcessRows(toggle: Locator) {
  await expect
    .poll(() => toggle.element().getAttribute("aria-controls"))
    .toMatch(/\S/);
  const ids = toggle
    .element()
    .getAttribute("aria-controls")!
    .trim()
    .split(/\s+/);
  return page.getBySelector(ids.map((id) => `#${CSS.escape(id)}`).join(","));
}
async function expectProcessExpanded(toggle: Locator, expanded: boolean) {
  await expect
    .element(toggle)
    .toHaveAttribute("aria-expanded", String(expanded));
  for (const row of (await controlledProcessRows(toggle)).elements()) {
    await expect.poll(() => row.checkVisibility()).toBe(expanded);
  }
}
beforeEach(async () => {
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        window.copiedText = text;
      }),
  );
});
test("anchored answers and creation results retain one whole process, its choice and unique terminal operations", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  const process = page.getBySelector(processToggleSelector).last();
  await process.click();
  await expectProcessExpanded(process, true);
  await flushSync(() => window.chatRefresh.answer());
  await expect
    .poll(() => page.getByText("选择紧凑布局", { exact: true }).length)
    .toBe(1);
  await expectProcessExpanded(
    page.getBySelector(processToggleSelector).last(),
    true,
  );
  const controlled = await controlledProcessRows(process);
  await expect.element(controlled.filter({ hasText: "sdable_request_user_input" })).toBeVisible();
  await expect.element(page.getByText("继续检查 15", { exact: true })).toBeVisible();
  expect(controlled.filter({ hasText: "继续检查 15" }).length).toBe(0);
  await flushSync(() => window.chatRefresh.insert());
  await expect
    .poll(() => page.getByText("已创建结果", { exact: true }).length)
    .toBe(1);
  await expect
    .poll(
      () =>
        page.getBySelector('[data-turn-capability="turn:assistant:15"]').length,
    )
    .toBe(1);
  await expect
    .poll(
      async () =>
        (await controlledProcessRows(process)).filter({
          hasText: "选择紧凑布局",
        }).length,
    )
    .toBe(0);
  await expect
    .element(page.getByText("选择紧凑布局", { exact: true }))
    .toBeVisible();
  await expect
    .poll(
      async () =>
        (await controlledProcessRows(process)).filter({ hasText: "已创建结果" })
          .length,
    )
    .toBe(0);
  await expect
    .element(page.getByText("已创建结果", { exact: true }))
    .toBeVisible();
  await page.getBySelector(".assistant-message__copy").last().click();
  expect(await window.copiedText).toContain("检查 15");
  expect(await window.copiedText).toContain("答案 15");
});
test("history prepend preserves the latest reading anchor and disclosure", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .element(page.getByText("答案 15", { exact: true }))
    .toBeVisible();
  const process = page
    .getBySelector('[data-reading-message="assistant:13"]')
    .getBySelector(processToggleSelector);
  await expect.element(process).toBeInTheDocument();
  // The reader leaves follow mode on user navigation, not on a layout scroll.
  process.element().focus({ preventScroll: true });
  await userEvent.keyboard("{ArrowUp}");
  process.element().scrollIntoView({ block: "center", behavior: "instant" });
  await userEvent.keyboard("{Enter}");
  await expectProcessExpanded(process, true);
  const anchor = page.getByText("答案 13", { exact: true });
  anchor.element().scrollIntoView({ block: "center", behavior: "instant" });
  await flushSync(() => window.chatRefresh.beginEarlier());
  const laterAnchor = page.getByText("答案 14", { exact: true });
  laterAnchor
    .element()
    .scrollIntoView({ block: "center", behavior: "instant" });
  // Let the virtual list observe the user's newer position before the request completes.
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const before = laterAnchor.element().getBoundingClientRect().y;
  expect(laterAnchor.element().checkVisibility()).toBe(true);
  await flushSync(() => window.chatRefresh.finishEarlier());
  await expectProcessExpanded(process, true);
  await expect
    .poll(async () => (await laterAnchor.element().getBoundingClientRect())!.y)
    .toBeCloseTo(before, 0);
  await flushSync(() => window.chatRefresh.refresh());
  await expect
    .poll(async () => (await laterAnchor.element().getBoundingClientRect())!.y)
    .toBeCloseTo(before, 0);
});
test("failure keeps readable history, retry preserves choices, and another Session starts with its own defaults", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await page.getBySelector(processToggleSelector).last().click();
  await flushSync(() =>
    (() => {
      window.chatRefresh.beginEarlier();
      window.chatRefresh.failEarlier();
    })(),
  );
  await expect
    .element(page.getByRole("alert", { exact: false }))
    .toHaveTextContent("读取更早消息失败，可重试");
  await expectProcessExpanded(
    page.getBySelector(processToggleSelector).last(),
    true,
  );
  await flushSync(() => window.chatRefresh.refresh());
  await expectProcessExpanded(
    page.getBySelector(processToggleSelector).last(),
    true,
  );
  await flushSync(() => window.chatRefresh.failTurn());
  await expect
    .element(page.getByText("继续检查 15", { exact: true }))
    .toBeVisible();
  await flushSync(() => window.chatRefresh.recoverTurn());
  await expectProcessExpanded(
    page.getBySelector(processToggleSelector).last(),
    true,
  );
  await flushSync(() => window.chatRefresh.switchSession());
  await expect
    .poll(() => page.getBySelector(processToggleSelector).length)
    .toBe(1);
  await expectProcessExpanded(page.getBySelector(processToggleSelector), false);
  await expect
    .poll(() => page.getByText("答案 15", { exact: true }).length)
    .toBe(0);
});
test("a tool-only tail keeps the original message copy usable and complete", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() => window.chatRefresh.splitTail());
  const copy = page.getBySelector(".assistant-message__copy").last();
  await expect.element(copy).toBeEnabled();
  await copy.click();
  expect(await window.copiedText).toContain("答案 15");
  expect(await window.copiedText).toContain("检查 15");
});
test("first final output collapses its process, and explicit input resumes following", async () => {
  await mount(new URL(`${url}?compose`, "http://fixture.test").search);
  await flushSync(() => window.chatRefresh.noFinal());
  await expect
    .poll(() => page.getBySelector(processToggleSelector).length)
    .toBe(0);
  await flushSync(() => window.chatRefresh.final());
  await expect
    .poll(() => page.getBySelector(processToggleSelector).length)
    .toBe(1);
  await expectProcessExpanded(page.getBySelector(processToggleSelector), false);
  await expect
    .poll(() => page.getBySelector(".assistant-turn-time--process").length)
    .toBe(1);
  await flushSync(() => window.chatRefresh.recoverTurn());
  await page.getByPlaceholder("输入", { exact: false }).fill("继续验证");
  const viewport = page.getBySelector(".assistant-thread__viewport");
  await flushSync(() =>
    ((element) => {
      element.scrollTop = 200;
    })(viewport.element()),
  );
  await page.getByRole("button", { name: "发送", exact: true }).click();
  await expect
    .poll(() =>
      ((element) =>
        element.scrollHeight - element.clientHeight - element.scrollTop)(
        viewport.element(),
      ),
    )
    .toBeLessThan(2);
});
