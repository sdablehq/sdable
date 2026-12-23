import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/subagent-delegation/entry";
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
  SessionEvent,
  SessionMessagePart,
} from "../../../apps/desktop/src/types/session";
import type { SubagentBrowser } from "./fixtures/subagent-delegation/entry";
declare const window: Window & SubagentBrowser;
const text = (id: string, value: string): SessionMessagePart => ({
  id,
  kind: "text",
  text: value,
  toolName: null,
  arguments: null,
  result: null,
  status: "complete",
  argumentsTruncated: false,
  resultTruncated: false,
  actionExecutionId: null,
});
const tool = (
  id: string,
  name: string,
  args: object,
  receipt: object,
): SessionMessagePart => ({
  ...text(id, ""),
  kind: "toolCall",
  toolName: name,
  toolData: { name: `mcp__sdable__${name}`, kind: "execute" },
  arguments: JSON.stringify(args),
  result: JSON.stringify(receipt),
});
const events: SessionEvent[] = [
  {
    eventId: "parent-first",
    sequence: 1,
    kind: "assistantMessage",
    content: "",
    parts: [
      text("before", "Before delegation"),
      tool(
        "create",
        "sdable_create_subagent",
        { task: "First task", agent: "codex", model: "test-model" },
        {
          sessionId: "child-a",
          turnId: "turn-1",
          accepted: true,
          created: true,
          started: false,
        },
      ),
      text("after", "After first delegation"),
    ],
  },
  {
    eventId: "parent-second",
    sequence: 2,
    kind: "assistantMessage",
    content: "",
    parts: [
      tool(
        "followup",
        "sdable_followup_subagent",
        { sessionId: "child-a", message: "Second task" },
        {
          sessionId: "child-a",
          turnId: "turn-2",
          accepted: true,
          created: false,
          started: false,
        },
      ),
      text("continued", "Parent continued"),
    ],
  },
];
const trigger = () => page.getBySelector(".subagent-sessions-trigger");
const panel = () => page.getBySelector(".subagent-sessions-popover");
const child = (id = "child-a") =>
  panel().getBySelector(`[data-session-id="${id}"]`);
async function openPanel() {
  if ((await trigger().element().getAttribute("aria-expanded")) !== "true")
    await trigger().click();
  await expect.element(panel()).toBeVisible();
  return panel();
}
async function expandChild(id = "child-a") {
  const entry = child(id);
  const toggle = entry.getBySelector(".compact-subagents__toggle");
  if ((await toggle.element().getAttribute("aria-expanded")) !== "true")
    await toggle.click();
  return entry;
}
async function expectReadOnlyCalls() {
  expect(
    await window.calls.filter(
      (call) =>
        ![
          "read_definition_materials",
          "get_session_navigation_projection",
          "list_agent_turns",
          "list_agent_events",
          "read_project_plan_entry",
          "list_evidence_reviews",
          "get_evidence_review",
          "list_session_messages",
          "read_session_realtime_snapshot",
          "get_agent_permission_attention",
          "get_agent_interaction",
        ].includes(call.command),
    ),
  ).toEqual([]);
}
const failureFact = (turnId: string, error: string): SessionEvent => ({
  eventId: `delegation-result:${turnId}`,
  sequence: 3,
  kind: "systemNotice",
  source: "delegated",
  parts: [],
  content: JSON.stringify({
    id: `delegation-result:${turnId}`,
    sequence: 3,
    sourceSessionId: "child-a",
    targetSessionId: "worker-a",
    sourceTurnId: turnId,
    kind: {
      result: {
        child_turn_id: turnId,
        parent_turn_id: "parent-turn",
        status: null,
        error,
        delivery_digest: null,
      },
    },
  }),
});
test("一个子身份在独立面板保留两轮结果，原消息和工具保持顺序", async () => {
  await mount();
  await flushSync(() =>
    ((value) => {
      window.turnRows = [
        window.turn("turn-1", "completed", "completed", 2),
        window.turn("turn-2", "running", null, 1),
      ];
      window.patchModel({ events: value });
      window.dispatchEvent(new Event("focus"));
    })(events),
  );
  await expect.element(trigger()).toHaveAttribute("aria-expanded", "false");
  await expect.element(trigger()).toMatchTextContent("1");
  await expect.element(panel()).not.toBeVisible();
  const thread = page.getBySelector(".assistant-thread");
  await expect
    .poll(
      () =>
        thread.getBySelector(
          ".compact-subagents, .evidence-review-conversation, .subagent-activity",
        ).length,
    )
    .toBe(0);
  const actions = page.getBySelector(".chat-workspace__session-actions");
  const archive = actions.getByRole("button", {
    name: /Archive/,
    exact: false,
  });
  const [archiveBox, triggerBox] = await Promise.all([
    archive.element().getBoundingClientRect(),
    trigger().element().getBoundingClientRect(),
  ]);
  expect(
    archiveBox &&
      triggerBox &&
      triggerBox.y >= archiveBox.y + archiveBox.height,
  ).toBeTruthy();
  await expect
    .element(thread.getByText("Parent continued", { exact: true }))
    .toBeVisible();
  await openPanel();
  const entry = await expandChild();
  await expect.element(entry).toMatchTextContent("First task");
  await expect.element(entry).toMatchTextContent("Completed");
  await expect.element(entry).toMatchTextContent("Second task");
  await expect.element(entry).toMatchTextContent("Running");
  const labels = [
    "Before delegation",
    "Create subagent",
    "After first delegation",
    "Follow up with subagent",
    "Parent continued",
  ];
  const conversationLabels = thread.getByText(
    new RegExp(`^(?:${[...labels, "First task", "Second task"].join("|")})$`),
  );
  await expect.poll(() => conversationLabels.elements()
    .filter(node => node.checkVisibility())
    .map(node => node.textContent?.trim())).toEqual(labels);
  await entry
    .getByRole("button", { name: "Research child", exact: true })
    .first()
    .click();
  await expect
    .element(
      page.getByRole("heading", { name: "Research child", exact: false }),
    )
    .toBeVisible();
  await expect.element(panel()).not.toBeVisible();
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expect.element(panel()).toBeVisible();
  await expect
    .element(child().getBySelector(".compact-subagents__toggle"))
    .toHaveAttribute("aria-expanded", "true");
  await flushSync(() =>
    window.emit(
      "sdable-agent-turn-updated",
      window.turn("turn-2", "failed", "failed", 2, "Second task failed"),
    ),
  );
  await expect.element(entry).toMatchTextContent("Second task failed");
  await expect.element(entry).toMatchTextContent("Completed");
  await expectReadOnlyCalls();
});
test("状态读取失败可以只读重试，保留已有结果并拒绝旧 revision", async () => {
  await mount();
  await flushSync(() =>
    ((value) => {
      window.turnRows = [window.turn("turn-1", "completed", "completed", 2)];
      window.patchModel({ events: [value] });
      window.dispatchEvent(new Event("focus"));
    })(events[0]!),
  );
  await openPanel();
  const entry = await expandChild();
  await expect.element(entry).toMatchTextContent("Completed");
  await flushSync(() =>
    (() => {
      window.emit(
        "sdable-agent-turn-updated",
        window.turn("turn-1", "failed", "failed", 3, "Newer failure"),
      );
      window.failReads = 1;
      window.dispatchEvent(new Event("focus"));
    })(),
  );
  await expect
    .poll(
      () =>
        entry
          .getByRole("alert", { exact: false })
          .filter({ hasText: "Turn read failed" }).length,
    )
    .toBe(1);
  await expect.element(entry).toMatchTextContent("Newer failure");
  await flushSync(() =>
    (() => {
      window.turnRows = [window.turn("turn-1", "completed", "completed", 1)];
    })(),
  );
  await entry
    .getByRole("button", { name: "Read activity again", exact: true })
    .click();
  await expect
    .poll(
      () =>
        entry
          .getByRole("alert", { exact: false })
          .filter({ hasText: "Turn read failed" }).length,
    )
    .toBe(0);
  await expect.element(entry).toMatchTextContent("Newer failure");
  await expectReadOnlyCalls();
});
test("已接纳但未开始保持未知，精确启动失败在关闭时可发现", async () => {
  await mount();
  await flushSync(() =>
    ((value) => window.patchModel({ events: [value] }))(events[0]!),
  );
  await expect.element(trigger()).toMatchTextContent("unconfirmed");
  await flushSync(() =>
    ((value) => window.patchModel({ governance: [value] }))(
      failureFact("turn-1", "Child startup failed"),
    ),
  );
  await expect.element(trigger()).toMatchTextContent("failure");
  await expect.element(trigger()).toHaveAttribute("aria-expanded", "false");
  await openPanel();
  const entry = await expandChild();
  await expect.element(entry).toMatchTextContent("Child startup failed");
  await expect.element(entry).not.toMatchTextContent("Completed");
  await expect
    .poll(() => page.getBySelector(".agent-history__governance").length)
    .toBe(0);
});
test("父正文仍恢复时可读取未定位子记录和独立失败", async () => {
  await mount();
  await flushSync(() =>
    ((value) => window.patchModel({ history: null, governance: [value] }))(
      failureFact("unplaced", "Unplaced startup failed"),
    ),
  );
  await expect
    .element(page.getBySelector(".agent-history__loading"))
    .toBeVisible();
  await expect.element(trigger()).toMatchTextContent("failure");
  await openPanel();
  const entry = await expandChild();
  await expect.element(entry).toMatchTextContent("Unplaced startup failed");
  await expect.element(entry).toMatchTextContent("not readable");
  await expect
    .poll(
      () => page.getBySelector(".assistant-thread .compact-subagents").length,
    )
    .toBe(0);
  expect(
    await window.calls.filter((call) => call.command === "list_agent_events"),
  ).toEqual([]);
});
for (const theme of ["light", "dark"]) {
  test(`${theme}主题支持键盘、长文本与就近关闭`, async () => {
    await mount();
    await flushSync(() =>
      ((theme) => {
        document.documentElement.dataset.theme = theme;
        document.documentElement.style.fontSize = "20px";
        window.patchModel({
          childTitle:
            "Research child with a deliberately long task name that remains readable in a narrow window",
        });
      })(theme),
    );
    await trigger().element().focus();
    await userEvent.keyboard("{Enter}");
    await expect.element(panel()).toBeVisible();
    const toggle = child().getBySelector(".compact-subagents__toggle");
    await toggle.element().focus();
    await userEvent.keyboard("{Enter}");
    await expect.element(toggle).toHaveAttribute("aria-expanded", "true");
    await userEvent.keyboard("{Escape}");
    await expect.element(panel()).not.toBeVisible();
    await expect.element(trigger()).toHaveFocus();
    await openPanel();
    await page.getBySelector("body").click({ position: { x: 1, y: 1 } });
    await expect.element(panel()).not.toBeVisible();
    await expectReadOnlyCalls();
  });
}
test("面板关闭仍显示待 Human 事项，读取失败重试不推定历史轮次", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      window.failReads = 1;
      window.attentionRows = [
        {
          requestId: "approval",
          projectId: "project-a",
          parentSessionId: "worker-a",
          sessionId: "child-a",
          turnId: "unknown-history-turn",
          title: "Approval",
          parentTitle: "Worker",
          sessionTitle: "Research child",
        },
      ];
      window.dispatchEvent(new Event("focus"));
    })(),
  );
  await expect.element(trigger()).toMatchTextContent("Human");
  await expect.element(trigger()).toHaveAttribute("aria-expanded", "false");
  await openPanel();
  const entry = await expandChild();
  await expect.element(entry).toMatchTextContent("Turn read failed");
  await entry
    .getByRole("button", { name: "Read activity again", exact: true })
    .click();
  await expect.element(entry).not.toMatchTextContent("Turn read failed");
  await expect.element(entry).not.toMatchTextContent("Completed");
  await expectReadOnlyCalls();
});
test("生命周期拒绝保留结果与原拒绝语义，不改称系统故障", async () => {
  await mount();
  await flushSync(() =>
    ((value) => {
      window.turnRows = [window.turn("turn-1", "completed", "completed", 2)];
      window.patchModel({ events: [value] });
      window.dispatchEvent(new Event("focus"));
    })(events[0]!),
  );
  await openPanel();
  const entry = await expandChild();
  await expect.element(entry).toMatchTextContent("Completed");
  await flushSync(() =>
    (() => {
      window.refuseReads = true;
      window.dispatchEvent(new Event("focus"));
    })(),
  );
  await expect
    .element(
      entry
        .getByRole("status", { exact: false })
        .filter({ hasText: "This operation was not executed." }),
    )
    .toBeVisible();
  await expect.element(entry).not.toMatchTextContent("Status read failed");
  await expect
    .poll(() => entry.getByRole("alert", { exact: false }).length)
    .toBe(0);
  await expect.element(entry).toMatchTextContent("Completed");
  await flushSync(() =>
    (() => {
      window.refuseReads = false;
    })(),
  );
  await entry
    .getByRole("button", { name: "Read activity again", exact: true })
    .click();
  await expect
    .element(entry)
    .not.toMatchTextContent("This operation was not executed.");
  await expectReadOnlyCalls();
});
vi.mock(
  "@desktop/features/projects/useProjectEntryModel",
  () => import("./fixtures/subagent-delegation/useProjectEntryModel"),
);
vi.mock(
  "@desktop/features/projects/useProjectEntryAgentActions",
  () => import("./fixtures/subagent-delegation/useProjectEntryAgentActions"),
);
vi.mock(
  "@desktop/features/projects/useProjectEntryLifecycleActions",
  () =>
    import("./fixtures/subagent-delegation/useProjectEntryLifecycleActions"),
);
vi.mock(
  "@desktop/features/projects/useProjectEntryProjectActions",
  () => import("./fixtures/subagent-delegation/useProjectEntryProjectActions"),
);
vi.mock(
  "@desktop/features/projects/useProjectEntrySessionActions",
  () => import("./fixtures/subagent-delegation/useProjectEntrySessionActions"),
);
vi.mock(
  "@desktop/features/projects/ProjectBoard",
  () => import("./fixtures/subagent-delegation/ProjectBoard"),
);
