import "../../fixtures/browser/browser-component";
import { expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { render } from "vitest-browser-react/pure";
import { ExecutionProgressDialog } from "../../../apps/desktop/src/features/actions/ActionExecutionDialog";
import { ExecutionProgress } from "../../../apps/desktop/src/features/actions/ExecutionProgress";
import { actionExecutionFixture } from "../../fixtures/data/domain-data";
import type { ActionExecution } from "../../../apps/desktop/src/types/action";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/button-surfaces.scss";
import "../../../apps/desktop/src/features/actions/ExecutionContent.scss";
test("failed execution diagnostics remain reachable and a new execution resets expanded details", async () => {
  await page.viewport(800, 600);
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  const surface = (execution: ActionExecution) => (
    <ExecutionProgressDialog
      execution={execution}
      locale="en-US"
      onClose={() => {}}
    >
      <ExecutionProgress execution={execution} locale="en-US" />
    </ExecutionProgressDialog>
  );
  const execution = actionExecutionFixture({
    id: "first",
    projectId: "project",
    kind: "resumeChange",
    status: "active",
    presentation: "dialog",
    steps: [{ key: "prepare", status: "active" }],
  });
  const view = await render(surface(execution));
  await expect.element(page.getByRole("dialog")).toBeVisible();
  const detail = "Build log ".repeat(2000) + "FINAL DIAGNOSTIC";
  const failed: ActionExecution = {
    ...execution,
    status: "failed",
    errorCode: 40001,
    blocker: detail,
    resultSummary: {
      code: 40001,
      message: "Operation failed",
      data: { technicalDetail: detail },
    },
    steps: [{ key: "prepare", status: "failed", detail }],
  };
  await view.rerender(surface(failed));
  const error = page.getBySelector(".error-projection");
  await expect
    .element(error.getBySelector(".error-projection__code"))
    .toHaveTextContent("40001");
  await error
    .getByRole("button", { name: "Copy error details", exact: true })
    .click();
  expect(copied.mock.calls[0]?.[0]).toContain("FINAL DIAGNOSTIC");
  await page
    .getByRole("button", { name: "Progress details", exact: true })
    .click();
  await expect
    .element(page.getBySelector(".progress-drawer"))
    .toMatchTextContent("FINAL DIAGNOSTIC");
  await expect
    .element(page.getByRole("button", { name: "Close", exact: true }))
    .toBeInViewport();
  await view.rerender(surface({ ...execution, id: "second" }));
  await expect
    .element(
      page.getBySelector('.execution-content[data-execution-id="second"]'),
    )
    .toBeVisible();
  await expect
    .element(page.getBySelector(".error-projection"))
    .not.toBeInTheDocument();
  await expect
    .element(page.getBySelector(".progress-drawer"))
    .not.toBeInTheDocument();
});
