import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/workspace-usage/entry";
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
for (const theme of ["light", "dark"]) {
  test(`${theme}: usage belongs to the address row and exposes the updated path`, async () => {
    await page.viewport(
      { width: 1100, height: 650 }.width,
      { width: 1100, height: 650 }.height,
    );
    await mount(new URL(`${url}?theme=${theme}`, "http://fixture.test").search);
    const row = page.getBySelector(".execution-workspace__environment-line");
    await expect
      .element(
        row.getByRole("button", { name: "查看工作区占用", exact: false }),
      )
      .toBeVisible();
    expect(
      await (window as any).calls.filter(
        (call: { command: string }) =>
          call.command === "inspect_attempt_workspace_usage",
      ),
    ).toHaveLength(0);
    await row
      .getByRole("button", { name: "查看工作区占用", exact: false })
      .click();
    await expect
      .element(row.getByRole("status", { exact: false }))
      .toHaveTextContent("3.00 GiB");
    await expect
      .poll(() => row.getByRole("status").element().getAttribute("title"))
      .toMatch(/175 个文件/);
    await expect
      .poll(
        () =>
          page.getByRole("button", { name: /回收|删除/, exact: false }).length,
      )
      .toBe(0);
    const bounds = await ((element) => ({
      width: element.getBoundingClientRect().width,
      parent: element.parentElement!.getBoundingClientRect().width,
    }))(page.getBySelector(".attempt-resources").element());
    expect(bounds.width / bounds.parent).toBeGreaterThan(0.98);
    const pathBox = await row
      .getBySelector("code")
      .element()
      .getBoundingClientRect();
    const usageBox = await row
      .getByRole("group", { name: "工作区占用", exact: false })
      .element()
      .getBoundingClientRect();
    expect(Math.abs(pathBox!.y - usageBox!.y)).toBeLessThan(10);
    await flushSync(() =>
      (window as any).changeWorkspace({
        workspacePath:
          "/workspace/projects/a-long-project-name/nested/change/worktree-with-a-long-name",
      }),
    );
    await row
      .getByRole("button", { name: "查看工作区占用", exact: false })
      .click();
    await expect
      .element(row.getByRole("status", { exact: false }))
      .toHaveTextContent("3.00 GiB");
    await expect(
      row.getByRole("button", { name: "复制路径", exact: false }),
    ).toBeInViewport();
    await expect(
      row.getByRole("button", { name: "刷新工作区占用", exact: false }),
    ).toBeInViewport();
    await expect
      .poll(() => row.getBySelector("code").element().getAttribute("title"))
      .toMatch(/worktree-with-a-long-name$/);
  });
}
test("explicit reading, loading, refresh, failure and retry retain the correct state", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      (window as any).mode = "hold";
    })(),
  );
  await page
    .getByRole("button", { name: "查看工作区占用", exact: false })
    .click();
  const usage = page.getByRole("group", { name: "工作区占用", exact: false });
  await expect
    .element(usage.getByRole("status", { exact: false }))
    .toHaveTextContent("统计中…");
  await expect
    .element(usage.getByRole("button", { exact: false }))
    .toBeDisabled();
  await flushSync(() => (window as any).finishUsage());
  await expect
    .element(usage.getByRole("status", { exact: false }))
    .toHaveTextContent("3.00 GiB");
  await flushSync(() =>
    (() => {
      (window as any).mode = "fail";
    })(),
  );
  await usage
    .getByRole("button", { name: "刷新工作区占用", exact: false })
    .click();
  await expect
    .element(usage.getByRole("status", { exact: false }))
    .toHaveTextContent("统计失败");
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(1);
  await expect
    .element(page.getBySelector(".error-notification"))
    .toMatchTextContent("40133");
  await flushSync(() =>
    (() => {
      (window as any).mode = "ready";
      (window as any).bytes = 512;
    })(),
  );
  await usage
    .getByRole("button", { name: "重新统计工作区占用", exact: false })
    .click();
  await expect
    .element(usage.getByRole("status", { exact: false }))
    .toHaveTextContent("512 B");
  await flushSync(() =>
    (() => {
      (window as any).bytes = 0;
    })(),
  );
  await usage
    .getByRole("button", { name: "刷新工作区占用", exact: false })
    .click();
  await expect
    .element(usage.getByRole("status", { exact: false }))
    .toHaveTextContent("0 B");
  expect(
    await (window as any).calls.filter(
      (call: { command: string }) =>
        call.command === "inspect_attempt_workspace_usage",
    ),
  ).toHaveLength(4);
});
test("late results do not cross workspace, Attempt or Project identity", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  for (const identity of [
    { workspacePath: "/workspace/other" },
    { attemptId: "other-attempt" },
    { projectId: "other-project" },
  ]) {
    await flushSync(() =>
      (() => {
        (window as any).mode = "hold";
      })(),
    );
    await page
      .getByRole("button", { name: "查看工作区占用", exact: false })
      .click();
    await expect
      .element(
        page
          .getByRole("group", { name: "工作区占用", exact: false })
          .getByRole("status", { exact: false }),
      )
      .toHaveTextContent("统计中…");
    await flushSync(() =>
      ((next) => (window as any).changeWorkspace(next))(identity),
    );
    await flushSync(() => (window as any).finishUsage());
    await expect
      .element(
        page.getByRole("button", { name: "查看工作区占用", exact: false }),
      )
      .toBeEnabled();
    await expect
      .poll(
        () =>
          page
            .getByRole("group", { name: "工作区占用", exact: false })
            .getByRole("status", { exact: false }).length,
      )
      .toBe(0);
  }
  await flushSync(() =>
    (() => {
      (window as any).mode = "ready";
      (window as any).bytes = 2048;
    })(),
  );
  await page
    .getByRole("button", { name: "查看工作区占用", exact: false })
    .click();
  await expect
    .element(
      page
        .getByRole("group", { name: "工作区占用", exact: false })
        .getByRole("status", { exact: false }),
    )
    .toHaveTextContent("2.00 KiB");
});
test("missing Attempt or path keeps charts without a usage command", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() => (window as any).changeWorkspace({ attemptId: null }));
  await expect
    .poll(
      () =>
        page.getByRole("group", { name: "工作区占用", exact: false }).length,
    )
    .toBe(0);
  await flushSync(() =>
    (window as any).changeWorkspace({ attemptId: "a", workspacePath: null }),
  );
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "查看工作区占用", exact: false })
          .length,
    )
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".attempt-resources__chart").length)
    .toBe(2);
  expect(
    await (window as any).calls.filter(
      (call: { command: string }) =>
        call.command === "inspect_attempt_workspace_usage",
    ),
  ).toHaveLength(0);
});
test("English copy, path opening and copying stay available", async () => {
  await mount(new URL(`${url}?locale=en-US`, "http://fixture.test").search);
  await flushSync(() =>
    vi
      .spyOn(navigator.clipboard, "writeText")
      .mockImplementation(async (text: string) => {
        (window as any).copied = text;
      }),
  );
  const row = page.getBySelector(".execution-workspace__environment-line");
  await row.getByRole("button", { name: "Copy path", exact: false }).click();
  expect(await (window as any).copied).toBe("/workspace/sdable/change-board");
  await row.getByRole("button", { exact: false }).first().click();
  expect(await (window as any).opened).toBe(1);
  await row
    .getByRole("button", { name: "Inspect workspace usage", exact: false })
    .click();
  await expect
    .element(row.getByRole("status", { exact: false }))
    .toHaveTextContent("3.00 GiB");
  await expect
    .element(
      row.getByRole("button", {
        name: "Refresh workspace usage",
        exact: false,
      }),
    )
    .toBeEnabled();
});
test("controlled retirement is unavailable without a failure notification or fabricated zero", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      (window as any).mode = "retiring";
    })(),
  );
  await page
    .getByRole("button", { name: "查看工作区占用", exact: false })
    .click();
  const usage = page.getByRole("group", { name: "工作区占用", exact: false });
  await expect
    .element(usage.getByRole("status", { exact: false }))
    .toHaveTextContent("当前阶段不可统计");
  await expect
    .poll(() => page.getBySelector(".error-notification").length)
    .toBe(0);
  await expect.element(usage).not.toMatchTextContent("0 B");
});
