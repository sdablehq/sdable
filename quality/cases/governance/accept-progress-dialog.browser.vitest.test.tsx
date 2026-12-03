import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/accept-progress-dialog/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
import type { AcceptStep } from "../../../apps/desktop/src/types/change.ts";
beforeEach(async () => {
  await mount();
});
const stepKeys: AcceptStep[] = [
  "archiveOpenSpec",
  "commitWorktree",
  "fastForwardDestination",
  "cleanupWorktree",
  "stopChangeSessions",
];
const steps = stepKeys.map((step) => ({
  step,
  state: "completed",
  result: `真实结果 ${step}`,
  error: null,
}));
const receipt = {
  projectId: "project",
  changeId: "change",
  commandId: "command",
  revision: 4,
  done: false,
  failed: false,
  failure: null,
  steps,
};
test("actual dialog shows checking, five domain results and final settlement before success", async () => {
  await flushSync(() => (window as any).startOperation());
  const dialog = page.getByRole("dialog", { exact: false });
  await expect
    .element(dialog.getByRole("button", { name: "停止本次验收", exact: true }))
    .toBeVisible();
  await expect.poll(() => dialog.getBySelector("ol li").length).toBe(0);
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        progress,
        execution: { ...w.execution, step: "stopChangeSessions" },
      });
    })(receipt),
  );
  await expect.poll(() => dialog.getBySelector("ol li").length).toBe(5);
  await expect
    .element(dialog.getByRole("button", { name: "停止本次验收", exact: true }))
    .toBeVisible();
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await dialog
    .getByRole("button", { name: /生成已接受 Change/, exact: false })
    .click();
  await expect.element(dialog).toMatchTextContent("真实结果 commitWorktree");
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        progress: { ...progress, done: true },
        execution: null,
        actions: [{ ...w.action, status: "completed" }],
      });
    })(receipt),
  );
  await expect
    .poll(
      () =>
        dialog.getByRole("button", { name: "停止本次验收", exact: true })
          .length,
    )
    .toBe(0);
  await dialog.getByRole("button", { name: "关闭", exact: true }).click();
  await expect.poll(() => dialog.length).toBe(0);
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        actions: [{ ...w.action, status: "completed", updatedAtMs: 3 }],
      });
    })(),
  );
  await expect.poll(() => dialog.length).toBe(0);
  expect(await (window as any).stops).toEqual([]);
});
test("direct terminal receipt is readable without an Action refresh or prior active event", async () => {
  await flushSync(() => (window as any).startOperation());
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "关闭", exact: true })
    .click();
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.startOperation("fast-terminal");
      w.publish({
        actions: [],
        execution: null,
        progress: null,
        results: [{ ...progress, commandId: "fast-terminal", done: true }],
      });
    })(receipt),
  );
  await expect
    .poll(
      () =>
        page
          .getByRole("dialog", { exact: false })
          .getByRole("button", { name: "停止本次验收", exact: true }).length,
    )
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByRole("dialog", { exact: false }).getBySelector("ol li")
          .length,
    )
    .toBe(5);
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "关闭", exact: true })
    .click();
  await expect
    .poll(() => page.getByRole("dialog", { exact: false }).length)
    .toBe(0);
  expect(await (window as any).recoveries).toEqual([]);
});
test("failure retains prior results and exposes recovery while another command cannot supply progress", async () => {
  await flushSync(() => (window as any).startOperation());
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        progress: { ...progress, commandId: "unrelated", done: true },
      });
    })(receipt),
  );
  await expect
    .poll(
      () =>
        page.getByRole("dialog", { exact: false }).getBySelector("ol li")
          .length,
    )
    .toBe(0);
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        execution: null,
        progress: {
          ...progress,
          failed: true,
          failure: {
            code: 30501,
            errorId: "commit-failure",
            message: "提交失败原诊断",
          },
          steps: [
            progress.steps[0],
            {
              ...progress.steps[1],
              state: "failed",
              result: null,
              error: {
                code: 30501,
                errorId: "commit-failure",
                message: "提交失败原诊断",
              },
            },
            ...progress.steps
              .slice(2)
              .map((step) => ({ ...step, state: "pending", result: null })),
          ],
        },
        actions: [{ ...w.action, status: "failed" }],
      });
    })(receipt),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await dialog.getByRole("button", { name: /归档方案/, exact: false }).click();
  await expect.element(dialog).toMatchTextContent("真实结果 archiveOpenSpec");
  await expect.element(dialog).toMatchTextContent("提交失败原诊断");
  await dialog
    .getByRole("button", { name: "恢复原验收", exact: false })
    .click();
  expect(await (window as any).recoveries).toEqual([["project", "change"]]);
});
test("explicit recovery keeps its new request and original receipt distinct after closing the old dialog", async () => {
  await flushSync(() => (window as any).startOperation());
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "关闭", exact: true })
    .click();
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.startOperation("recovery-request");
      w.publish({
        actions: [
          {
            ...w.action,
            id: "recovery-action",
            sourceCommandId: "recovery-request",
            resultSummary: { acceptCommandId: "command" },
          },
        ],
        execution: {
          ...w.execution,
          commandId: "recovery-request",
          executionId: "recovery-worker",
          step: "stopChangeSessions",
        },
        progress,
        requests: { command: "recovery-request" },
      });
    })(receipt),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await dialog
    .getByRole("button", { name: /生成已接受 Change/, exact: false })
    .click();
  await expect.element(dialog).toMatchTextContent("真实结果 commitWorktree");
  await dialog
    .getByRole("button", { name: "停止本次验收", exact: false })
    .click();
  expect(await (window as any).stops).toEqual([
    ["project", "change", "recovery-worker"],
  ]);
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        execution: null,
        progress: null,
        actions: [],
        results: [{ ...progress, done: true }],
      });
    })(receipt),
  );
  await expect
    .poll(
      () =>
        dialog.getByRole("button", { name: "停止本次验收", exact: true })
          .length,
    )
    .toBe(0);
  await expect.poll(() => dialog.getBySelector("ol li").length).toBe(5);
});
test("current Host recovery progress replaces an earlier failed command cache", async () => {
  await flushSync(() => (window as any).startOperation());
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.startOperation("recovery-request");
      w.publish({
        results: [
          {
            ...progress,
            failed: true,
            failure: "previous failed response",
            steps: progress.steps.map((step) => ({
              ...step,
              state: "failed",
              result: null,
            })),
          },
        ],
        actions: [
          {
            ...w.action,
            id: "recovery-action",
            sourceCommandId: "recovery-request",
            resultSummary: { acceptCommandId: "command" },
          },
        ],
        execution: {
          ...w.execution,
          commandId: "recovery-request",
          executionId: "recovery-worker",
          step: "stopChangeSessions",
        },
        requests: { command: "recovery-request" },
        progress,
      });
    })(receipt),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await expect
    .element(dialog.getByRole("button", { name: "停止本次验收", exact: true }))
    .toBeVisible();
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await dialog
    .getByRole("button", { name: /生成已接受 Change/, exact: false })
    .click();
  await expect.element(dialog).toMatchTextContent("真实结果 commitWorktree");
  await expect
    .element(dialog)
    .not.toMatchTextContent("previous failed response");
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        progress: { ...progress, done: true },
        execution: null,
        actions: [
          {
            ...w.action,
            id: "recovery-action",
            sourceCommandId: "recovery-request",
            resultSummary: { acceptCommandId: "command" },
            status: "completed",
          },
        ],
      });
    })(receipt),
  );
  await expect
    .poll(
      () =>
        dialog.getByRole("button", { name: "停止本次验收", exact: true })
          .length,
    )
    .toBe(0);
  await expect
    .element(dialog)
    .not.toMatchTextContent("previous failed response");
});
test("StopAll unconfirmed resources remain readable and dismiss stays closed across snapshots", async () => {
  await flushSync(() => (window as any).startOperation());
  await page
    .getByRole("dialog", { exact: false })
    .getByRole("button", { name: "关闭", exact: true })
    .click();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.startOperation("stop-command");
      w.publish({
        actions: [
          {
            ...w.action,
            id: "stop-action",
            sourceCommandId: "stop-command",
            kind: "stopAll",
            status: "needsInput",
            outputs: [
              { kind: "resource", label: "pending resource: worker-1" },
            ],
          },
        ],
        execution: null,
      });
    })(),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await expect.element(dialog).toMatchTextContent("pending resource: worker-1");
  await dialog.getByRole("button", { name: "关闭", exact: true }).click();
  await expect.poll(() => dialog.length).toBe(0);
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        actions: [
          {
            ...w.action,
            id: "stop-action",
            sourceCommandId: "stop-command",
            kind: "stopAll",
            status: "needsInput",
            updatedAtMs: 3,
            outputs: [
              { kind: "resource", label: "pending resource: worker-1" },
            ],
          },
        ],
      });
    })(),
  );
  await expect.poll(() => dialog.length).toBe(0);
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.startOperation("input-command");
      w.publish({
        actions: [
          {
            ...w.action,
            id: "input-action",
            sourceCommandId: "input-command",
            kind: "defineChange",
            status: "needsInput",
          },
        ],
      });
    })(),
  );
  await expect.poll(() => dialog.length).toBe(1);
  await expect
    .poll(
      () => dialog.getByRole("button", { name: "关闭", exact: true }).length,
    )
    .toBe(1);
  await dialog.getByRole("button", { name: "关闭", exact: true }).click();
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.publish({
        actions: [
          {
            ...w.action,
            id: "input-action",
            sourceCommandId: "input-command",
            kind: "defineChange",
            status: "needsInput",
            updatedAtMs: 3,
          },
        ],
      });
    })(),
  );
  await expect.poll(() => dialog.length).toBe(0);
  expect(await (window as any).stops).toEqual([]);
});
test("terminal receipt remains readable while a nonempty Action observation is still older", async () => {
  await flushSync(() => (window as any).startOperation());
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.publish({
        progress: { ...progress, done: true },
        execution: null,
        actions: [
          {
            ...w.action,
            steps: [
              {
                key: "commitWorktree",
                status: "pending",
                detail: "较旧的Action观察",
              },
            ],
          },
        ],
      });
    })(receipt),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await expect
    .poll(
      () =>
        dialog.getByRole("button", { name: "停止本次验收", exact: true })
          .length,
    )
    .toBe(0);
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await dialog
    .getByRole("button", { name: /生成已接受 Change/, exact: false })
    .click();
  await expect.element(dialog).toMatchTextContent("真实结果 commitWorktree");
  expect(await (window as any).accepts).toEqual([]);
});
test("pending closure only reads on continue and forces the exact known remainder after Human click", async () => {
  await flushSync(() => (window as any).startOperation());
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      const remaining = [
        {
          sessionId: "session",
          instanceId: "instance-1",
          observationId: "attempt-1",
          phase: "resourceVerification",
          reason: "等待原实例核验",
        },
        {
          sessionId: "unknown",
          instanceId: "",
          observationId: "",
          phase: "ownershipUnknown",
          reason: "归属未知保留",
        },
      ];
      w.pendingPair = {
        requestCommandId: "command",
        closingState: "awaitingDecision",
        closingObservation: { remaining, observedAtMs: 5000 },
        progress: {
          ...progress,
          closing: {
            remaining: remaining.map((item) => ({
              ...item,
              observationId: "historical-observation",
            })),
            observedAtMs: 1000,
          },
        },
        actionExecution: {
          ...w.action,
          status: "needsInput",
          steps: [
            {
              key: "stopChangeSessions",
              label: "关闭所属连接",
              status: "active",
              detail: "真实资源仍待确认",
            },
          ],
        },
        observationRevision: 30,
      };
      w.readObservation = w.pendingPair;
      w.observePair(w.pendingPair);
    })(receipt),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await expect.element(dialog).toMatchTextContent("资源关闭尚未确认");
  await expect.element(dialog).toMatchTextContent("等待原实例核验");
  expect(await (window as any).forces).toEqual([]);
  await dialog.getByRole("button", { name: "继续等待", exact: true }).click();
  expect(await (window as any).reads).toEqual(["command"]);
  expect(await (window as any).forces).toEqual([]);
  await dialog
    .getByRole("button", { name: "强制关闭剩余资源", exact: true })
    .click();
  const calls = await (window as any).forceArgs;
  expect(calls).toHaveLength(1);
  expect(calls[0].slice(0, 4)).toEqual([
    "project",
    "change",
    4,
    "original-accepted-basis",
  ]);
  expect(calls[0][4]).toEqual([
    {
      sessionId: "session",
      instanceId: "instance-1",
      observationId: "attempt-1",
      phase: "resourceVerification",
      reason: "等待原实例核验",
    },
  ]);
  expect(await (window as any).accepts).toEqual([]);
});
test("ownership unknown or empty remainder never offers force", async () => {
  await flushSync(() => (window as any).startOperation());
  await flushSync(() =>
    ((progress) => {
      const w = window as any;
      w.observePair({
        requestCommandId: "command",
        closingState: "awaitingDecision",
        closingObservation: {
          remaining: [
            {
              sessionId: "session",
              instanceId: "",
              observationId: "",
              phase: "ownershipUnknown",
              reason: "未知",
            },
          ],
          observedAtMs: 5000,
        },
        progress: {
          ...progress,
          closing: {
            remaining: [
              {
                sessionId: "session",
                instanceId: "",
                observationId: "",
                phase: "ownershipUnknown",
                reason: "未知",
              },
            ],
            observedAtMs: 5000,
          },
        },
        actionExecution: null,
        observationRevision: 30,
      });
    })(receipt),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  await expect
    .poll(
      () =>
        dialog.getByRole("button", { name: "继续等待", exact: true }).length,
    )
    .toBe(1);
  await expect
    .poll(
      () =>
        dialog.getByRole("button", { name: "强制关闭剩余资源", exact: true })
          .length,
    )
    .toBe(0);
});
test("new Accept plan keeps confirmed closure before workspace cleanup", async () => {
  await flushSync(() => (window as any).startOperation());
  await flushSync(() =>
    (() => {
      const w = window as any;
      const keys = [
        "archiveOpenSpec",
        "commitWorktree",
        "fastForwardDestination",
        "stopChangeSessions",
        "cleanupWorktree",
      ];
      const steps = keys.map((key, index) => ({
        key,
        status: index < 3 ? "completed" : index === 3 ? "active" : "pending",
        dependsOn: index ? [keys[index - 1]] : [],
      }));
      w.orderedAction = { ...w.action, revision: 2, steps };
      w.orderedProgress = {
        projectId: "project",
        changeId: "change",
        commandId: "command",
        revision: 4,
        done: false,
        failed: false,
        failure: null,
        steps: keys.map((step, index) => ({
          step,
          state: index < 3 ? "completed" : index === 3 ? "active" : "pending",
          result: null,
          error: null,
        })),
      };
      w.observePair({
        requestCommandId: "command",
        closingState: "observing",
        closingObservation: null,
        progress: w.orderedProgress,
        actionExecution: w.orderedAction,
        observationRevision: 50,
      });
    })(),
  );
  const dialog = page.getByRole("dialog", { exact: false });
  const rows = dialog.getBySelector(".status-list > li");
  await expect.poll(() => rows.length).toBe(5);
  await expect.element(rows.nth(3)).toHaveAttribute("data-status", "running");
  await expect
    .element(rows.nth(4))
    .toHaveAttribute("data-status", "dependency-blocked");
  await flushSync(() =>
    (() => {
      const w = window as any;
      w.observePair({
        requestCommandId: "command",
        closingState: "closed",
        closingObservation: null,
        observationRevision: 51,
        progress: {
          ...w.orderedProgress,
          steps: w.orderedProgress.steps.map((step: any) =>
            step.step === "stopChangeSessions"
              ? { ...step, state: "completed" }
              : step.step === "cleanupWorktree"
                ? { ...step, state: "active" }
                : step,
          ),
        },
        actionExecution: {
          ...w.orderedAction,
          revision: 3,
          steps: w.orderedAction.steps.map((step: any) =>
            step.key === "stopChangeSessions"
              ? { ...step, status: "completed" }
              : step.key === "cleanupWorktree"
                ? { ...step, status: "active" }
                : step,
          ),
        },
      });
    })(),
  );
  await expect.element(rows.nth(3)).toHaveAttribute("data-status", "success");
  await expect.element(rows.nth(4)).toHaveAttribute("data-status", "running");
  await dialog.getByRole("button", { name: "进度详情", exact: true }).click();
  await rows.nth(4).getByRole("button", { exact: false }).click();
  await expect
    .element(dialog.getBySelector(".progress-drawer__content"))
    .toMatchTextContent("关闭 Change 会话");
});
vi.mock("@desktop/lib/desktop", async (original) => ({
  ...(await original<typeof import("@desktop/lib/desktop")>()),
  ...(await import("./fixtures/accept-progress-dialog/desktop")),
}));
