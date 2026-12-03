import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/acceptance-stop/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
async function mountStopPanel(open = true) {
  await mount();
  if (open)
    await page.getByRole("button", { name: "查看详情", exact: true }).click();
}
test("stop targets the Host execution and waits for Host facts before removing the control", async () => {
  await mountStopPanel();
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  await expect
    .element(page.getByRole("button", { name: "正在停止验收…", exact: false }))
    .toBeDisabled();
  expect(await (window as any).stops).toEqual([
    { projectId: "project", changeId: "change", executionId: "execution-7" },
  ]);
  await flushSync(() =>
    (window as any).rejectStop({
      code: 30501,
      message: "停止执行未确认",
      errorId: "stop-original",
    }),
  );
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeEnabled();
  await expect
    .element(page.getBySelector(".error-projection"))
    .toMatchTextContent("停止执行未确认");
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  await flushSync(() => (window as any).resolveStop(null));
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeVisible();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: null,
        acceptProgress: {
          ...w.progress,
          failed: true,
          failure: "用户停止",
          steps: [
            { ...w.progress.steps[0] },
            { ...w.progress.steps[1], state: "failed", error: "用户停止" },
          ],
        },
      });
    })(),
  );
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "停止本次验收", exact: false }).length,
    )
    .toBe(0);
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "进度详情", exact: true })
    .click();
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: /归档方案/, exact: false })
    .click();
  await expect
    .element(page.getByText("已归档", { exact: false }))
    .toBeVisible();
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("用户停止");
});
test("same commandId with new executionId rejects late stop results across recovery and Changes", async () => {
  await mountStopPanel();
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: { ...w.execution, executionId: "recovery-8" },
        acceptProgress: w.progress,
      });
    })(),
  );
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeEnabled();
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  await flushSync(() =>
    (window as any).stopRequests[0].reject({
      code: 30501,
      message: "旧执行迟到失败",
      errorId: "old-stop",
    }),
  );
  await expect
    .element(page.getByRole("button", { name: "正在停止验收…", exact: false }))
    .toBeDisabled();
  await expect
    .poll(() => page.getBySelector(".error-projection").length)
    .toBe(0);
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: {
          ...w.execution,
          projectId: "other-project",
          changeId: "other-change",
          executionId: "other-9",
        },
        acceptProgress: null,
      });
    })(),
  );
  await page.getByRole("button", { name: "查看详情", exact: true }).click();
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  await flushSync(() => (window as any).stopRequests[1].resolve(null));
  await expect
    .element(page.getByRole("button", { name: "正在停止验收…", exact: false }))
    .toBeDisabled();
  expect(await (window as any).stops).toEqual([
    { projectId: "project", changeId: "change", executionId: "execution-7" },
    { projectId: "project", changeId: "change", executionId: "recovery-8" },
    {
      projectId: "other-project",
      changeId: "other-change",
      executionId: "other-9",
    },
  ]);
  await flushSync(() =>
    (window as any).stopRequests[2].reject({
      code: 30501,
      message: "当前停止未确认",
      errorId: "current-stop",
    }),
  );
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeEnabled();
  await expect
    .element(page.getBySelector(".error-projection"))
    .toMatchTextContent("当前停止未确认");
  await expect
    .element(page.getBySelector(".error-projection"))
    .not.toMatchTextContent("旧执行迟到失败");
});
test("preflight owner without progress can stop and retains unconfirmed failure on re-entry", async () => {
  await mountStopPanel();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: { ...w.execution, step: null },
        acceptProgress: null,
      });
    })(),
  );
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeEnabled();
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  await flushSync(() =>
    (() => {
      const w = window as any;
      const failure = {
        code: 30501,
        message: "原执行仍未确认退出",
        errorId: "host-stop-failure",
      };
      w.publish({
        acceptExecution: {
          ...w.execution,
          step: null,
          stopping: true,
          stopFailure: failure,
        },
        acceptProgress: null,
      });
      w.rejectStop(failure);
    })(),
  );
  await expect
    .element(page.getBySelector(".error-projection"))
    .toMatchTextContent("原执行仍未确认退出");
  await flushSync(() => (window as any).showPanel(false));
  await expect
    .poll(() => page.getBySelector(".error-projection").length)
    .toBe(0);
  await flushSync(() => (window as any).showPanel(true));
  await expect
    .element(page.getBySelector(".error-projection"))
    .toMatchTextContent("原执行仍未确认退出");
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeEnabled();
  await page
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  expect(await (window as any).stops).toEqual([
    { projectId: "project", changeId: "change", executionId: "execution-7" },
    { projectId: "project", changeId: "change", executionId: "execution-7" },
  ]);
});
test("Done detail hides its summary and divider while the open dialog retains the completed receipt", async () => {
  await mountStopPanel();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.completed = {
        ...w.progress,
        done: true,
        steps: w.progress.steps.map((step: any) => ({
          ...step,
          state: "completed",
          result: step.result ?? "真实提交结果",
        })),
      };
      w.publish({
        state: { stage: "done" },
        acceptExecution: null,
        acceptProgress: w.completed,
      });
    })(),
  );
  await expect
    .poll(
      () => page.getByRole("region", { name: "验收情况", exact: false }).length,
    )
    .toBe(0);
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "进度详情", exact: true })
    .click();
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("真实提交结果");
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "停止本次验收", exact: false }).length,
    )
    .toBe(0);
  expect(await (window as any).completed.done).toBe(true);
  expect(await (window as any).stops).toEqual([]);
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await expect
    .poll(() => page.getByRole("dialog", { exact: false }).length)
    .toBe(0);
  await expect
    .element(page.getByRole("region", { name: "代码复核", exact: false }))
    .toBeVisible();
});
test("summary distinguishes live recovery, stopped receipts and actual failure without expanding the page", async () => {
  await mountStopPanel(false);
  const summary = page.getByRole("region", { name: "验收情况", exact: false });
  await expect.element(summary).toHaveTextContent("验收情况：进行中查看详情");
  await expect
    .poll(() => page.getByText("已归档", { exact: true }).length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "停止本次验收", exact: false }).length,
    )
    .toBe(0);
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: null,
        acceptProgress: {
          ...w.progress,
          failed: true,
          failure: "保留实际失败",
        },
      });
      w.publishActions([{ ...w.action, status: "failed", errorCode: 80001 }]);
    })(),
  );
  await expect.element(summary).toHaveTextContent("验收情况：失败查看详情");
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publishActions([{ ...w.action, status: "failed", errorCode: 80002 }]);
    })(),
  );
  await expect.element(summary).toHaveTextContent("验收情况：未完成查看详情");
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: { ...w.execution, executionId: "recovery" },
      });
    })(),
  );
  await expect.element(summary).toHaveTextContent("验收情况：进行中查看详情");
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: {
          ...w.execution,
          stopping: true,
          stopFailure: {
            code: 80004,
            message: "尚未退出",
            errorId: "stop-current",
          },
        },
      });
    })(),
  );
  await expect.element(summary).toHaveTextContent("验收情况：失败查看详情");
  await page.getByRole("button", { name: "查看详情", exact: true }).click();
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("尚未退出");
  await expect
    .element(page.getByRole("button", { name: "停止本次验收", exact: false }))
    .toBeEnabled();
});
test("summary reopens the same live dialog and preserves recovery without dispatching on read", async () => {
  await mountStopPanel(false);
  await page.getByRole("button", { name: "查看详情", exact: true }).click();
  await expect
    .poll(() => page.getByRole("dialog", { exact: false }).length)
    .toBe(1);
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "进度详情", exact: true })
    .click();
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: /归档方案/, exact: false })
    .click();
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("已归档");
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        acceptExecution: null,
        acceptProgress: {
          ...w.progress,
          failed: true,
          failure: "本轮提交失败",
        },
      });
    })(),
  );
  await page.getByRole("button", { name: "查看详情", exact: true }).click();
  await expect
    .poll(() => page.getByRole("dialog", { exact: false }).length)
    .toBe(1);
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("本轮提交失败");
  await expect
    .element(page.getByRole("button", { name: "恢复原验收", exact: false }))
    .toBeVisible();
  expect(
    await {
      stops: (window as any).stops,
      recoveries: (window as any).recoveries,
    },
  ).toEqual({ stops: [], recoveries: [] });
  await page.getByRole("button", { name: "恢复原验收", exact: false }).click();
  expect(await (window as any).recoveries).toEqual([["project", "change"]]);
});
test("acceptance summary is keyboard readable and disappears when absent", async () => {
  await mountStopPanel(false);
  const summary = page.getByRole("region", { name: "验收情况", exact: false });
  await page
    .getByRole("button", { name: "查看详情", exact: true })
    .element()
    .focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toBeVisible();
  await page.getByRole("button", { name: "关闭", exact: true }).click();
  await flushSync(() =>
    (window as any).publish({ acceptExecution: null, acceptProgress: null }),
  );
  await expect.poll(() => summary.length).toBe(0);
  await expect
    .poll(
      () => page.getByRole("button", { name: "查看详情", exact: true }).length,
    )
    .toBe(0);
  await expect
    .element(page.getByRole("region", { name: "代码复核", exact: false }))
    .toBeVisible();
});
vi.mock("@desktop/lib/desktop", async (original) => ({
  ...(await original<typeof import("@desktop/lib/desktop")>()),
  ...(await import("./fixtures/acceptance-stop/desktop")),
}));
