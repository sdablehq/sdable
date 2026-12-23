import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { render } from "vitest-browser-react/pure";
import { createFixture } from "./fixtures/subagent-detail/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  await render(createFixture());
}

test("reviewer text targets the WorkRound-selected original session", async () => {
  await flushSync(() =>
    (() => {
      Object.assign(window, {
        reviewStatus: "failed",
        continuationOverride: {
          canContinue: true,
          reason: null,
          active: false,
          stopRequested: false,
        },
      });
    })(),
  );
  await mount();
  await page.getByRole("button", { name: "Open review", exact: false }).click();
  const guidance = page.getByRole("textbox", {
    name: "Review guidance",
    exact: false,
  });
  await guidance.fill("Check recovery");
  await page
    .getBySelector(".reviewer-continuation")
    .getByRole("button", { name: "Send", exact: false })
    .click();
  await expect
    .poll(() =>
      (window as any).calls.filter(
        (call: any) => call.command === "send_agent_message",
      ),
    )
    .toHaveLength(1);
  const call = await (window as any).calls.find(
    (item: any) => item.command === "send_agent_message",
  ).args;
  expect(call).toMatchObject({
    sessionId: "review",
    model: "review-model",
    content: "Check recovery",
    images: [],
    messageSource: "composer",
    permissionMode: "requestApproval",
  });
  expect(call.turnId).toMatch(/^turn:/);
  await expect.element(guidance).toHaveValue("");
});
test("child detail reads its own history and returning retains the parent input and scroll", async () => {
  await mount();
  const draft = page.getByRole("textbox", {
    name: "Parent draft",
    exact: false,
  });
  await draft.fill("Unsent parent text");
  await flushSync(() =>
    ((element) => {
      element.scrollTop = 120;
    })(page.getBySelector(".assistant-thread__viewport").element()),
  );
  await page.getByRole("button", { name: "Open child", exact: false }).click();
  await expect
    .element(
      page.getByRole("heading", { name: "Inspect fixtures", exact: false }),
    )
    .toBeVisible();
  await expect
    .element(page.getByText("child-model", { exact: false }))
    .toBeVisible();
  await expect
    .element(page.getBySelector(".subagent-detail__task"))
    .toHaveTextContent("Inspect the fixtures");
  await expect
    .poll(
      () =>
        page.getBySelector(".subagent-conversation-switch .assistant-composer")
          .length,
    )
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".subagent-conversation-switch > .chat-workspace .chat-workspace__session-actions button",
        ).length,
    )
    .toBe(0);
  await expect
    .poll(() =>
      (window as any).calls.map((call: any) => [
        call.command,
        call.args.sessionId,
      ]),
    )
    .toContainEqual(["list_agent_events", "child"]);
  expect(
    await (window as any).calls.filter((call: any) =>
      call.command.includes("evidence_review"),
    ),
  ).toEqual([]);
  await page.getByRole("button", { name: "Back", exact: true }).click();
  await expect.element(draft).toHaveValue("Unsent parent text");
  expect(
    await ((element) => element.scrollTop)(
      page.getBySelector(".assistant-thread__viewport").element(),
    ),
  ).toBe(120);
});
test("WorkRound Reviewer uses the shared Header and visible left progress with a read-only result", async () => {
  await mount();
  await page.getByRole("button", { name: "Open review", exact: false }).click();
  await expect
    .element(page.getByRole("heading", { name: "Shared Change", exact: false }))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".workspace-page-header:visible").length)
    .toBe(1);
  const progress = page.getByRole("navigation", {
    name: "Work-round progress",
    exact: false,
  });
  await expect.element(progress).toBeVisible();
  await expect
    .poll(
      () =>
        progress.getBySelector(".work-round-progress__round .work-round-node")
          .length,
    )
    .toBe(1);
  await progress.getBySelector(".work-round-node").first().click();
  await expect
    .element(page.getByRole("dialog", { exact: false }))
    .toMatchTextContent("Submission 1");
  await userEvent.keyboard("{Escape}");
  await expect
    .poll(() => page.getByRole("dialog", { exact: false }).length)
    .toBe(0);
  const track = await progress.element().getBoundingClientRect();
  const conversation = await page
    .getBySelector(".chat-workspace__content")
    .element()
    .getBoundingClientRect();
  expect(track!.x + track!.width).toBeLessThanOrEqual(conversation!.x);
  const trigger = page.getByRole("button", {
    name: "This proof review",
    exact: false,
  });
  await expect.element(trigger).toBeVisible();
  await expect
    .element(page.getBySelector(".subagent-detail__meta"))
    .toMatchTextContent("No active Turn");
  await expect
    .poll(
      () =>
        page.getBySelector(".subagent-conversation-switch .assistant-composer")
          .length,
    )
    .toBe(0);
  await expect
    .poll(() =>
      (window as any).calls.map((call: any) => [
        call.command,
        call.args.sessionId,
      ]),
    )
    .toContainEqual(["list_agent_events", "review"]);
  const archive = page
    .getBySelector(".chat-workspace--embedded")
    .getByRole("button", { name: "Archive conversation", exact: true });
  await expect.element(archive).toBeVisible();
  const archiveBox = await archive.element().getBoundingClientRect();
  const triggerBox = await trigger.element().getBoundingClientRect();
  expect(triggerBox!.y).toBeGreaterThanOrEqual(
    archiveBox!.y + archiveBox!.height,
  );
  expect(triggerBox!.x).toBe(archiveBox!.x);
  await trigger.click();
  const popover = page.getBySelector(".reviewer-review-popover");
  await expect
    .element(popover)
    .toMatchTextContent("Persisted result for review");
  await expect
    .element(popover)
    .toMatchTextContent("Saved codebase reason for review");
  await expect.element(popover).toMatchTextContent("Frozen worker promise");
  await popover.getByRole("button", { name: "Close", exact: true }).click();
  await expect.element(trigger).toHaveFocus();
  for (const [status, label] of [
    ["working", "Review in progress"],
    ["incomplete", "No review result yet"],
  ]) {
    await flushSync(() =>
      ((status) => (window as any).setReviewStatus(status))(status),
    );
    await trigger.click();
    await expect
      .element(
        popover.getBySelector(
          ".evidence-review-summary .evidence-review-status",
        ),
      )
      .toHaveTextContent(label!);
    await expect
      .element(popover)
      .not.toMatchTextContent("Persisted result for review");
    await popover.getByRole("button", { name: "Close", exact: true }).click();
    await expect.element(trigger).toHaveFocus();
  }
});
test("reviewer fixed result remains reachable when chat history fails", async () => {
  await flushSync(() =>
    (() => {
      (window as any).failHistory = true;
    })(),
  );
  await mount();
  await page.getByRole("button", { name: "Open review", exact: false }).click();
  const fixed = page.getByRole("button", {
    name: "This proof review",
    exact: false,
  });
  await expect.poll(() => fixed.length).toBe(1);
  await fixed.click();
  const popover = page.getBySelector(".reviewer-review-popover");
  await expect
    .element(popover.getBySelector(".evidence-review-content"))
    .toHaveAttribute("data-review-session-id", "review");
  await expect
    .element(popover)
    .toMatchTextContent("Saved codebase reason for review");
  expect(
    await (window as any).calls
      .filter((call: any) => call.command === "get_evidence_review")
      .every((call: any) => call.args.reviewSessionId === "review"),
  ).toBe(true);
});
test("reviewer retains one formal result header entry alongside its accepted submit tool", async () => {
  await flushSync(() =>
    (() => {
      const state = window as any;
      const part = (id: string, value: string) => ({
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
      state.reviewEvents = [
        {
          eventId: "review-message",
          sequence: 1,
          kind: "assistantMessage",
          content: "",
          parts: [
            part("before", "Review observation"),
            {
              id: "review-submit",
              kind: "toolCall",
              text: "",
              toolName: "Submit review",
              toolData: {
                name: "mcp.sdable.sdable_submit_evidence_review",
                kind: "execute",
              },
              arguments: "{}",
              result: JSON.stringify({
                reviewerSessionId: "review",
                readyRequestId: "ready-request",
                status: "accepted",
              }),
              status: "complete",
              argumentsTruncated: false,
              resultTruncated: false,
              actionExecutionId: null,
            },
            part("after", "Reviewer continued"),
          ],
        },
      ];
    })(),
  );
  await mount();
  await page.getByRole("button", { name: "Open review", exact: false }).click();
  const thread = page.getBySelector(
    ".subagent-conversation-switch .assistant-thread",
  );
  await expect
    .poll(() => thread.getBySelector(".evidence-review-conversation").length)
    .toBe(0);
  await expect
    .poll(() => thread.getBySelector(".evidence-review-entry").length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "This proof review", exact: false })
          .length,
    )
    .toBe(1);
  await expect
    .element(thread.getByText("Reviewer continued", { exact: true }))
    .toBeVisible();
  const order = await ((element) =>
    ["Review observation", "Submit evidence review", "Reviewer continued"].map(
      (value) => element.textContent?.indexOf(value) ?? -1,
    ))(thread.element());
  expect(
    order.every(
      (value, index) =>
        value >= 0 && (index === 0 || value > order[index - 1]!),
    ),
  ).toBe(true);
  expect(
    await (window as any).calls.filter(
      (call: any) =>
        ![
          "list_agent_events",
          "read_project_plan_entry",
          "list_agent_turns",
          "list_evidence_reviews",
          "get_evidence_review",
          "get_work_round_control",
          "get_work_round_projection",
          "get_session_navigation_projection",
          "read_definition_materials",
          "read_session_realtime_snapshot",
        ].includes(call.command),
    ),
  ).toEqual([]);
});
test("reviewer header result entry remains unique when the earlier submit page arrives", async () => {
  await flushSync(() =>
    (() => {
      const state = window as any;
      const text = (id: string, value: string) => ({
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
      state.reviewPages = {
        newer: [
          {
            eventId: "later-review",
            sequence: 2,
            kind: "assistantMessage",
            content: "Reviewer continued",
            parts: [text("later", "Reviewer continued")],
          },
        ],
        older: [
          {
            eventId: "review-submit-message",
            sequence: 1,
            kind: "assistantMessage",
            content: "",
            parts: [
              text("before", "Review observation"),
              {
                id: "review-submit",
                kind: "toolCall",
                text: "",
                toolName: "Submit review",
                toolData: {
                  name: "mcp.sdable.sdable_submit_evidence_review",
                  kind: "execute",
                },
                arguments: "{}",
                result: JSON.stringify({
                  reviewerSessionId: "review",
                  readyRequestId: "ready-request",
                  status: "accepted",
                }),
                status: "complete",
                argumentsTruncated: false,
                resultTruncated: false,
                actionExecutionId: null,
              },
            ],
          },
        ],
      };
    })(),
  );
  await mount();
  await page.getByRole("button", { name: "Open review", exact: false }).click();
  const thread = page.getBySelector(
    ".subagent-conversation-switch .assistant-thread",
  );
  await expect
    .poll(() => thread.getBySelector(".evidence-review-entry").length)
    .toBe(0);
  await expect
    .poll(
      () =>
        page.getByRole("button", { name: "This proof review", exact: false })
          .length,
    )
    .toBe(1);
  await expect
    .poll(() => thread.getBySelector(".evidence-review-conversation").length)
    .toBe(0);
  const viewport = thread.getBySelector(".assistant-thread__viewport");
  await flushSync(() =>
    ((node) => {
      node.scrollTop = 0;
      node.dispatchEvent(new Event("scroll"));
    })(viewport.element()),
  );
  await expect
    .element(thread.getByText("Review observation", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => thread.getBySelector(".evidence-review-conversation").length)
    .toBe(0);
  await expect
    .poll(() => thread.getBySelector(".evidence-review-entry").length)
    .toBe(0);
  await expect
    .element(thread.getByText("Reviewer continued", { exact: true }))
    .toBeVisible();
  const order = await ((element) =>
    ["Review observation", "Submit evidence review", "Reviewer continued"].map(
      (value) => element.textContent?.indexOf(value) ?? -1,
    ))(thread.element());
  expect(
    order.every(
      (value, index) =>
        value >= 0 && (index === 0 || value > order[index - 1]!),
    ),
  ).toBe(true);
  expect(
    await (window as any).calls.filter(
      (call: any) =>
        call.command === "list_agent_events" &&
        call.args.beforeCursor === "older",
    ).length,
  ).toBe(1);
});
test("switching child Sessions does not show the previous Turn", async () => {
  await mount();
  await page.getByRole("button", { name: "Open child", exact: false }).click();
  await expect
    .poll(() =>
      (window as any).calls.some(
        (call: any) =>
          call.command === "list_agent_turns" &&
          call.args.sessionId === "child",
      ),
    )
    .toBe(true);
  await flushSync(() =>
    (window as any).emit("sdable-agent-turn-updated", {
      id: "old-turn",
      sessionId: "child",
      eventId: "old-event",
      status: "failed",
      phase: "terminal",
      outcome: "failed",
      startedAtMs: 1,
      finishedAtMs: 2,
      error: "Old child failure",
      revision: 2,
    }),
  );
  await expect
    .element(page.getBySelector(".error-projection__summary"))
    .toHaveTextContent("Old child failure");
  await flushSync(() => (window as any).switchChild());
  await expect
    .element(
      page.getByRole("heading", { name: "Other fixtures", exact: false }),
    )
    .toBeVisible();
  await expect
    .poll(() => page.getByText("Old child failure", { exact: false }).length)
    .toBe(0);
  await expect
    .poll(() =>
      (window as any).calls.some(
        (call: any) =>
          call.command === "list_agent_turns" &&
          call.args.sessionId === "other-child",
      ),
    )
    .toBe(true);
});
beforeEach(() => {
  Object.assign(window, {
    reviewStatus: "changesRequested",
    failHistory: false,
    reviewPages: null,
    reviewEvents: null,
    continuationOverride: undefined,
    sendOutcome: undefined,
  });
});
