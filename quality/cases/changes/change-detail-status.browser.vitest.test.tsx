import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/change-detail-status/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
import type {
  ChangeRuntimeState,
  RunningRuntimeActivity,
} from "../../../apps/desktop/src/types/projection";
const running = (
  kind: RunningRuntimeActivity["kind"],
  reason?: string,
): Extract<
  ChangeRuntimeState,
  {
    stage: "running";
  }
> => ({
  stage: "running",
  activity: { kind },
  attention: reason ? { interactionIds: [reason] } : null,
  notices: reason ? ["attention"] : [],
});
const ready = (kind: string) => ({
  stage: "ready",
  acceptance: { kind, commandId: "c" },
});
function update(patch: Record<string, unknown>) {
  flushSync(() => (window as any).updateStatus(patch));
}
beforeEach(async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  await mount();
});
test("ordinary snapshots hide the bar without reserving height or replaying completion", async () => {
  const bar = page.getBySelector(".change-detail-status");
  for (const state of [
    null,
    { stage: "draft", activity: "editable" },
    running("executing"),
    running("idle"),
    { stage: "done" },
    { stage: "cancelled" },
  ]) {
    await update({ mounted: false });
    await update({ mounted: true, state });
    await expect.poll(() => bar.length).toBe(0);
    expect(
      await ((node) => node.getBoundingClientRect().height)(
        page.getBySelector("#summary").element(),
      ),
    ).toBe(0);
  }
});
test("success lasts three seconds without refresh, locale or tab changes extending the timer", async () => {
  const bar = page.getBySelector(".change-detail-status");
  await update({ state: running("idle") });
  await expect.poll(() => bar.length).toBe(0);
  await update({ state: running("executing") });
  await expect.element(bar).toHaveTextContent("启动完成");
  await vi.advanceTimersByTimeAsync(1500);
  await update({
    state: running("executing"),
    locale: "en-US",
    activeTab: "runtime",
  });
  await expect.element(bar).toHaveTextContent("Started");
  await vi.advanceTimersByTimeAsync(1600);
  await expect.poll(() => bar.length).toBe(0);
  await update({ state: running("executing") });
  await expect.poll(() => bar.length).toBe(0);
});
test("attention replaces completion, failures persist and recovery resumes", async () => {
  const bar = page.getBySelector(".change-detail-status");
  await update({ state: running("idle") });
  await update({ state: running("executing") });
  await expect.element(bar).toHaveTextContent("启动完成");
  await update({ state: running("idle") });
  await expect.element(bar).toHaveTextContent("本次执行已结束");
  await update({ state: running("idle", "需要授权执行命令") });
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("有待处理事项");
  await expect
    .poll(
      () =>
        bar
          .getBySelector(".change-detail-status__reason")
          .query()
          ?.checkVisibility() ?? false,
    )
    .toBe(false);
  await vi.advanceTimersByTimeAsync(5000);
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("有待处理事项");
  await expect
    .poll(
      () =>
        bar
          .getBySelector(".change-detail-status__reason")
          .query()
          ?.checkVisibility() ?? false,
    )
    .toBe(false);
  await bar.getByRole("button", { name: "查看运行", exact: false }).click();
  await expect
    .element(bar.getByRole("button", { name: "查看运行", exact: false }))
    .toBeVisible();
  await update({ state: ready("recoverable") });
  await vi.advanceTimersByTimeAsync(5000);
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("验收过程需要恢复");
  await update({ state: ready("integrating") });
  await expect.element(bar).toHaveTextContent("正在集成");
  await expect
    .poll(() => bar.getByRole("button", { exact: false }).length)
    .toBe(0);
  await vi.advanceTimersByTimeAsync(3500);
  await expect.element(bar).toHaveTextContent("正在集成");
  await update({ state: ready("finalizing") });
  await expect.element(bar).toHaveTextContent("正在收尾");
  await update({ state: { stage: "done" } });
  await expect.element(bar).toHaveTextContent("已完成验收");
  await vi.advanceTimersByTimeAsync(3100);
  await expect.poll(() => bar.length).toBe(0);
});
test("change identity, missing projection and unmount clear observation and old timers", async () => {
  const bar = page.getBySelector(".change-detail-status");
  await update({ state: ready("integrating") });
  await update({ state: { stage: "done" } });
  await expect.element(bar).toHaveTextContent("已完成验收");
  await update({ id: "b" });
  await expect.poll(() => bar.length).toBe(0);
  await update({ id: "a" });
  await expect.poll(() => bar.length).toBe(0);
  await update({ state: running("executing") });
  await update({ state: { stage: "cancelled" } });
  await expect.element(bar).toHaveTextContent("已取消");
  await update({ mounted: false });
  await update({ mounted: true });
  await expect.poll(() => bar.length).toBe(0);
  await update({ state: running("idle") });
  await update({ state: null });
  await update({ state: running("executing") });
  await expect.poll(() => bar.length).toBe(0);
  await vi.advanceTimersByTimeAsync(5000);
  await expect.poll(() => bar.length).toBe(0);
});
test("integrity overrides decisions and pending definition work does not mask actual attention", async () => {
  const bar = page.getBySelector(".change-detail-status");
  await update({
    state: running("idle"),
    revision: { approved: false, proposal: null },
  });
  await expect.poll(() => bar.length).toBe(0);
  await update({ revision: { approved: false, proposal: {} } });
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("等待确认定义修改");
  await expect
    .element(bar.getByRole("button", { name: "查看运行", exact: false }))
    .toBeVisible();
  await update({ activeTab: "runtime" });
  await expect
    .element(bar.getByRole("button", { name: "查看运行", exact: false }))
    .toBeVisible();
  await update({ state: running("idle", "实际阻塞") });
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("有待处理事项");
  await expect
    .poll(
      () =>
        bar
          .getBySelector(".change-detail-status__reason")
          .query()
          ?.checkVisibility() ?? false,
    )
    .toBe(false);
  await update({ healthy: false });
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("运行状态不一致");
  await vi.advanceTimersByTimeAsync(5000);
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("运行状态不一致");
});
test("question attention navigates to the shared interaction owner without a copied reason", async () => {
  await update({ state: running("idle", "question-a") });
  const bar = page.getBySelector(".change-detail-status");
  await expect
    .element(bar.getByRole("status", { exact: false }))
    .toHaveTextContent("有待处理事项");
  await expect.poll(() => bar.getBySelector("details").length).toBe(0);
  await bar.getByRole("button", { name: "查看运行", exact: false }).click();
  await expect
    .element(page.getBySelector("main"))
    .toHaveAttribute("data-tab", "runtime");
  await update({ state: running("idle", "question-b") });
  await expect.poll(() => bar.getBySelector("details").length).toBe(0);
});
test("navigation underlines only the actual destination tab name in both locales", async () => {
  const bar = page.getBySelector(".change-detail-status");
  for (const [state, revision, zh, en] of [
    [running("idle", "reason"), null, "运行", "Runtime"],
    [running("idle"), { approved: false, proposal: {} }, "运行", "Runtime"],
    [ready("awaitingHuman"), null, "需求与验收", "Requirements & review"],
  ] as const) {
    for (const [locale, name] of [
      ["zh-CN", zh],
      ["en-US", en],
    ] as const) {
      await update({ state, revision, locale });
      const navigation = bar.getByRole("button", { exact: false });
      const target = navigation.getBySelector(".change-detail-status__target");
      await expect.element(target).toHaveTextContent(name);
      await expect
        .poll(() =>
          getComputedStyle(target.element()).getPropertyValue(
            "text-decoration-line",
          ),
        )
        .toBe("underline");
      await expect
        .poll(() =>
          getComputedStyle(navigation.element()).getPropertyValue(
            "text-decoration-line",
          ),
        )
        .toBe("none");
      await expect(navigation).toHaveAccessibleName(
        (locale === "zh-CN" ? "查看" : "View ") + name,
      );
    }
  }
});
