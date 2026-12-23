import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/evidence-review-result/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("code summary is available on hover and focus before full same-source review", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.mode("requirement");
      state.directory.codeReview = state.makeReview({
        status: "approved",
        verdicts: [
          {
            requirementKey: "req",
            approved: false,
            summary: "Native recovery still missing.",
            reason: "Full R failure reason.",
          },
        ],
      });
      state.reviews.review = state.directory.codeReview;
      state.refresh();
    })(),
  );
  const summary = page.getBySelector(".change-code-review");
  await expect
    .element(summary)
    .not.toMatchTextContent("Saved code summary: recovery verified.");
  const info = summary.getByLabelText("Review summary", { exact: true });
  await info.hover();
  await expect
    .element(page.getByRole("tooltip", { exact: false }))
    .toHaveTextContent("Saved code summary: recovery verified.");
  await userEvent.unhover(document.body);
  await userEvent.keyboard("{Escape}");
  await summary
    .getByRole("button", { name: "View", exact: true })
    .element()
    .focus();
  await userEvent.keyboard("{Shift>}{Tab}{/Shift}");
  await expect.element(info).toHaveFocus();
  await expect
    .element(page.getByRole("tooltip", { exact: false }))
    .toHaveTextContent("Saved code summary: recovery verified.");
  await userEvent.keyboard("{Escape}");
  await expect
    .element(summary)
    .not.toMatchTextContent("Code is sound on the saved basis.");
  await summary
    .getByRole("button", { name: "View", exact: true })
    .element()
    .focus();
  await userEvent.keyboard("{Enter}");
  const popover = page.getBySelector(".reviewer-review-popover");
  await expect
    .element(popover)
    .toMatchTextContent("Code is sound on the saved basis.");
  await expect
    .element(popover)
    .toMatchTextContent("Native recovery still missing.");
  await expect.element(popover).toMatchTextContent("Full R failure reason.");
  await expect.element(popover).not.toMatchTextContent("Accepted");
  await userEvent.keyboard("{Escape}");
  await expect
    .element(summary.getByRole("button", { name: "View", exact: true }))
    .toHaveFocus();
  await expect
    .poll(
      () => page.getBySelector("#requirement .evidence-review-entries").length,
    )
    .toBe(0);
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.directory.codeReview.codebase.summary = null;
      state.refresh();
    })(),
  );
  await expect.poll(() => info.length).toBe(0);
  await expect.element(summary).toMatchTextContent("Code approved");
  await expect.element(summary).not.toMatchTextContent("No author summary");
});
test("reviewer and code summary read the same persisted Review; historical absence never invents a summary", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.reviews.review.codebase.summary = null;
      state.reviews.review.evidence[0].summary = null;
      state.mode("reviewer");
    })(),
  );
  await page
    .getByRole("button", { name: "This proof review", exact: true })
    .click();
  const popover = page.getBySelector(".reviewer-review-popover");
  await expect
    .element(popover.getBySelector(".evidence-review-content"))
    .toHaveAttribute("data-review-session-id", "review");
  await expect
    .element(popover)
    .toMatchTextContent("No author summary recorded");
  await popover.getBySelector(".evidence-review-materials > summary").click();
  await expect.element(popover).toMatchTextContent("Exact observation.");
  await expect.element(popover).toMatchTextContent("Recovery was not observed");
  await expect
    .element(popover)
    .toMatchTextContent("This evidence does not demonstrate recovery.");
  await userEvent.keyboard("{Escape}");
  expect(
    await (window as any).calls.every((call: any) =>
      ["get_evidence_review", "list_evidence_reviews"].includes(call.command),
    ),
  ).toBe(true);
});
test("shared formal detail retries reads and rejects late responses across Review identities", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.holdReads = true;
      state.showReview({
        projectId: "project",
        changeId: "change",
        reviewSessionId: "review",
      });
    })(),
  );
  await page
    .getByRole("button", { name: "Open selected review", exact: true })
    .click();
  await expect.poll(() => (window as any).pending.length).toBe(1);
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.showReview({
        projectId: "next",
        changeId: "other",
        reviewSessionId: "current",
      });
    })(),
  );
  await expect.poll(() => (window as any).pending.length).toBe(2);
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.pending[1].resolve(
        state.makeReview({
          ...state.pending[1].args,
          codebase: {
            approved: false,
            summary: null,
            reason: "Current detail",
          },
        }),
      );
      state.pending[0].reject("Stale failure");
    })(),
  );
  const dialog = page.getBySelector(".reviewer-review-popover");
  await expect.element(dialog).toMatchTextContent("Current detail");
  await expect.element(dialog).not.toMatchTextContent("Stale failure");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.holdReads = false;
      state.failRead = true;
    })(),
  );
  await dialog.getByRole("button", { name: "Read again", exact: true }).click();
  await expect.element(dialog).toMatchTextContent("Review store unavailable");
  await expect.element(dialog).toMatchTextContent("Current detail");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.failRead = false;
      state.reviews.current = state.makeReview({
        projectId: "next",
        changeId: "other",
        reviewSessionId: "current",
        status: "failed",
        verdicts: null,
        failure: "Transport stopped",
        codebase: null,
      });
    })(),
  );
  await dialog.getByRole("button", { name: "Read again", exact: true }).click();
  await expect.element(dialog).toMatchTextContent("Transport stopped");
  await expect.element(dialog).not.toMatchTextContent("Code changes requested");
});
test("summary persists from Running with no R and preserves compact responsive styling", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.directory = {
        revision: 1,
        reviews: [],
        nextCursor: null,
        codeReview: null,
        reviewInProgress: false,
      };
      state.mode("requirement");
      state.showRequirements(false);
      state.refresh();
    })(),
  );
  const summary = page.getBySelector(".change-code-review");
  await expect.element(summary).toMatchTextContent("Not reviewed yet");
  await expect
    .poll(() => summary.getByRole("button", { exact: false }).length)
    .toBe(0);
  for (const stage of ["Ready", "Cancelled"]) {
    await flushSync(() =>
      ((stage) => (window as any).setChange({ stage, attemptId: "attempt" }))(
        stage,
      ),
    );
    await expect.element(summary).toBeVisible();
  }
  await flushSync(() =>
    (window as any).setChange({ stage: "Done", attemptId: "attempt" }),
  );
  await expect.poll(() => summary.length).toBe(0);
  await flushSync(() =>
    (window as any).setChange({ stage: "Draft", attemptId: null }),
  );
  await expect.poll(() => summary.length).toBe(0);
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.setChange({ stage: "Running", attemptId: "attempt" });
      state.showRequirements(true);
    })(),
  );
  await expect.element(summary).toBeVisible();
  const box = await summary.element().getBoundingClientRect();
  const firstRequirement = await page
    .getBySelector("#requirement .execution-verification__requirement")
    .first()
    .element()
    .getBoundingClientRect();
  expect(box!.y + box!.height).toBeLessThanOrEqual(firstRequirement!.y);
  for (const theme of ["light", "dark"]) {
    await flushSync(() =>
      ((theme) => {
        document.documentElement.dataset.theme = theme;
      })(theme),
    );
    const style = await ((element) => {
      const css = getComputedStyle(element);
      return {
        bottom: css.borderBottomWidth,
        top: css.borderTopWidth,
        background: css.backgroundColor,
        overflow: element.scrollWidth > element.clientWidth,
      };
    })(summary.element());
    expect(style).toEqual({
      bottom: "1px",
      top: "0px",
      background: "rgba(0, 0, 0, 0)",
      overflow: false,
    });
    await expect.poll(() => summary.getBySelector("svg").length).toBe(0);
  }
});
test("summary distinguishes active, failed, interrupted, rejected, historical and unknown results", async () => {
  await mount();
  await flushSync(() => (window as any).mode("requirement"));
  const summary = page.getBySelector(".change-code-review");
  const cases = [
    {
      status: "working",
      applicability: "current",
      title: "Review in progress",
    },
    { status: "failed", applicability: "current", title: "Review incomplete" },
    {
      status: "incomplete",
      applicability: "current",
      title: "No formal conclusion",
    },
    {
      status: "changesRequested",
      applicability: "current",
      title: "Code changes requested",
    },
    {
      status: "approved",
      applicability: "historical",
      title: "Result out of date",
    },
    {
      status: "approved",
      applicability: "unknown",
      title: "Applicability unknown",
    },
  ];
  for (const state of cases) {
    await flushSync(() =>
      ((state) => {
        const win = window as any;
        win.directory.codeReview = win.makeReview({
          status: state.status,
          applicability: {
            state: state.applicability,
            reason: "Observed applicability",
          },
        });
        win.refresh();
      })(state),
    );
    await expect
      .element(summary.getBySelector("strong"))
      .toHaveTextContent(state.title);
  }
});
test("summary retains marked last read on failure, retries, and rejects a late Change response", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.mode("requirement");
      state.failList = true;
      state.refresh();
    })(),
  );
  const summary = page.getBySelector(".change-code-review");
  await expect.element(summary).toMatchTextContent("Read failed");
  await expect.element(summary).toMatchTextContent("Last read");
  await expect.element(summary).toMatchTextContent("Code changes requested");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.failList = false;
      state.directory.codeReview = state.makeReview({ status: "approved" });
    })(),
  );
  await summary
    .getByRole("button", { name: "Read again", exact: false })
    .click();
  await expect.element(summary).toMatchTextContent("Code approved");
  await expect.element(summary).not.toMatchTextContent("Last read");
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.failList = true;
      state.selectScope({ projectId: "next", changeId: "unreadable" });
    })(),
  );
  await expect.element(summary).toMatchTextContent("Temporarily unavailable");
  await expect
    .poll(
      () => summary.getByRole("button", { name: "View", exact: true }).length,
    )
    .toBe(0);
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.failList = false;
      state.holdLists = true;
      state.selectScope({ projectId: "next", changeId: "old" });
    })(),
  );
  await expect.poll(() => (window as any).pendingLists.length).toBe(1);
  await flushSync(() =>
    (window as any).selectScope({ projectId: "next", changeId: "current" }),
  );
  await expect.poll(() => (window as any).pendingLists.length).toBe(2);
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.pendingLists[1].resolve({
        revision: 1,
        reviews: [],
        nextCursor: null,
        codeReview: state.makeReview({
          ...state.pendingLists[1].args,
          status: "changesRequested",
        }),
        reviewInProgress: false,
      });
      state.pendingLists[0].resolve({
        revision: 1,
        reviews: [],
        nextCursor: null,
        codeReview: state.makeReview({
          ...state.pendingLists[0].args,
          status: "approved",
        }),
        reviewInProgress: false,
      });
    })(),
  );
  await expect
    .element(summary.getBySelector("strong"))
    .toHaveTextContent("Code changes requested");
  await summary.getByRole("button", { name: "View", exact: true }).click();
  expect(
    await (window as any).calls
      .filter((call: any) => call.command === "get_evidence_review")
      .at(-1).args,
  ).toMatchObject({ projectId: "next", changeId: "current" });
});
test("English review localizes stored observations and preserves original explanations", async () => {
  await mount();
  await flushSync(() =>
    (() => {
      const state = window as any;
      state.reviews.review = state.makeReview({
        applicability: { state: "unknown", reason: "无法核对当前材料" },
        previewContext: {
          availability: "unavailable",
          reason: "预览服务尚未就绪",
          diagnostic: null,
          projectServices: null,
          selection: null,
          services: [
            {
              serviceId: "web",
              name: "Sample",
              availability: "unavailable",
              state: "stopped",
              presentation: "embeddedWeb",
              error: null,
              diagnostic: null,
            },
          ],
        },
      });
      state.mode("reviewer");
    })(),
  );
  await page
    .getByRole("button", { name: "This proof review", exact: true })
    .click();
  const review = page.getBySelector(".evidence-review-content");
  await expect
    .element(review.getByText("Applicability unknown", { exact: true }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        review
          .getByText("无法核对当前材料", { exact: true })
          .query()
          ?.checkVisibility() ?? false,
    )
    .toBe(false);
  await review
    .getByText("Original explanation", { exact: true })
    .first()
    .click();
  await expect
    .element(review.getByText("无法核对当前材料", { exact: true }))
    .toBeVisible();
  await review
    .getByText("Preview capability facts for this review", { exact: true })
    .click();
  await expect
    .element(review.getByText("Embedded web view", { exact: true }))
    .toBeVisible();
  await expect
    .element(review.getByText("Stopped", { exact: true }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        review
          .getByText("预览服务尚未就绪", { exact: true })
          .query()
          ?.checkVisibility() ?? false,
    )
    .toBe(false);
});
