import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { render } from "vitest-browser-react/pure";
import { ActionsFixture } from "./fixtures/change-deletion-progress/entry-2";
import { DeletionFixture } from "./fixtures/change-deletion-progress/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";

test("deletion dialog renders real snapshots, failure, retry and completion", async () => {
  await page.viewport(
    { width: 900, height: 800 }.width,
    { width: 900, height: 800 }.height,
  );
  await render(<DeletionFixture />);
  const dialog = page.getByRole("dialog", { exact: false });
  await expect.element(dialog).toMatchTextContent("删除这个 Change？");
  await expect.element(dialog).not.toMatchTextContent("NAME MUST NOT APPEAR");
  await expect
    .poll(
      () => dialog.getByRole("button", { name: "关闭", exact: true }).length,
    )
    .toBe(0);
  await expect.poll(() => dialog.getBySelector("ol").length).toBe(0);
  await dialog.getByRole("button", { name: "确认删除", exact: true }).click();
  await expect
    .poll(() =>
      dialog
        .getBySelector(".status-list__title strong")
        .elements()
        .map((element) => element.textContent?.trim()),
    )
    .toEqual([
      "停止执行与会话",
      "释放运行资源",
      "移除工作目录",
      "清除会话内容",
      "清除无引用材料",
      "清除记录并保存结果",
    ]);
  await expect
    .element(dialog.getBySelector('[data-status="running"]'))
    .toMatchTextContent("停止执行与会话");
  await flushSync(() =>
    (window as any).renderDeletion("deleting", [
      "sessionsStopped",
      "runtimeBindings",
    ]),
  );
  await expect
    .poll(() => dialog.getBySelector('[data-status="success"]').length)
    .toBe(2);
  await expect
    .element(dialog.getBySelector('[data-status="running"]'))
    .toMatchTextContent("移除工作目录");
  await flushSync(() =>
    (window as any).renderDeletion("failed", [
      "sessionsStopped",
      "runtimeBindings",
    ]),
  );
  await expect
    .element(dialog.getBySelector('[data-status="failed"]'))
    .toMatchTextContent("移除工作目录");
  await dialog.getByRole("button", { name: "重试", exact: true }).click();
  await expect
    .poll(() => dialog.getBySelector('[data-status="success"]').length)
    .toBe(2);
  await expect
    .element(dialog.getBySelector('[data-status="running"]'))
    .toMatchTextContent("移除工作目录");
  await flushSync(() => (window as any).renderDeletion("deleted"));
  await expect
    .poll(() => dialog.getBySelector('[data-status="success"]').length)
    .toBe(6);
  await expect
    .element(dialog.getByRole("button", { name: "关闭", exact: true }))
    .toBeVisible();
});
test("detail deletion keeps its own capability independent from execution controls", async () => {
  await render(<ActionsFixture />);
  await expect
    .element(page.getByRole("button", { name: "删除", exact: true }))
    .toBeEnabled();
  await expect
    .poll(() => page.getByRole("button", { name: "停止", exact: true }).length)
    .toBe(0);
  await expect
    .poll(() => page.getByRole("button", { name: "移除", exact: true }).length)
    .toBe(0);
  await flushSync(() => (window as any).renderActions("allowed"));
  await expect
    .poll(() => page.getByRole("button", { name: "停止", exact: true }).length)
    .toBe(0);
  for (const activity of ["idle", "executing"]) {
    await flushSync(() =>
      ((activity) =>
        (window as any).renderActions(
          activity === "executing" ? "allowed" : "satisfied",
          activity,
          true,
        ))(activity),
    );
    await expect
      .poll(
        () =>
          page.getByRole("button", { name: "查看待处理项", exact: false })
            .length,
      )
      .toBe(0);
    await page.getByRole("button", { name: "删除", exact: true }).click();
    expect(await (window as any).deleted).toBe(true);
    await flushSync(() =>
      (() => {
        (window as any).deleted = false;
      })(),
    );
  }
  await flushSync(() =>
    (window as any).renderActions("satisfied", "idle", true, "blocked"),
  );
  await expect
    .element(page.getByRole("button", { name: "删除", exact: true }))
    .toBeDisabled();
  await flushSync(() =>
    (window as any).renderActions(
      "allowed",
      "executing",
      true,
      "allowed",
      "stop",
    ),
  );
  await expect
    .element(page.getByRole("button", { name: "删除", exact: true }))
    .toBeDisabled();
});
