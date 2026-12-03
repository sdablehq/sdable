import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { mockIPC } from "@tauri-apps/api/mocks";
import { render } from "vitest-browser-react/pure";
import { useState } from "react";
import { useChangeProjection } from "../../../apps/desktop/src/features/projects/useChangeProjection";
import { ErrorProjection } from "../../../apps/desktop/src/components/ui/ErrorProjection";
import type { ChangeProjection } from "../../../apps/desktop/src/types/projection";
import { changeFixture, changeRuntimeFixture } from "../../fixtures/data/domain-data";
test("revision refresh and failure preserve detail DOM; switching identity hides it", async () => {
  const reads: {
    resolve: (value: ChangeProjection) => void;
    reject: (reason: Error) => void;
  }[] = [];
  mockIPC(
    (command) => {
      if (command === "get_change_projection")
        return new Promise<ChangeProjection>((resolve, reject) =>
          reads.push({ resolve, reject }),
        );
      throw new Error(`Unexpected command: ${command}`);
    },
    { shouldMockEvents: true },
  );
  function Harness() {
    const [revision, setRevision] = useState(1);
    const [id, setId] = useState("c");
    const detail = useChangeProjection("p", id, revision, 0);
    return (
      <>
        <button onClick={() => setRevision((value) => value + 1)}>
          Refresh revision
        </button>
        <button onClick={() => setId("other")}>Other Change</button>
        {detail.detail && (
          <section data-testid="detail">{detail.detail.change.title}</section>
        )}
        {detail.error && <ErrorProjection error={detail.error} />}
        <button
          disabled={
            detail.currentDetail?.capabilities.editDraft.status !== "allowed"
          }
        >
          Edit detail
        </button>
      </>
    );
  }
  await render(<Harness />);
  const runtime = changeRuntimeFixture({
    state: { stage: "draft", activity: "editable" },
  });
  reads[0]!.resolve({
    ...runtime,
    change: changeFixture({
      id: "c",
      projectId: "p",
      stage: "Draft",
      title: "Loaded",
    }),
    capabilities: { ...runtime.capabilities, editDraft: { status: "allowed" } },
  });
  const detail = page.getByTestId("detail");
  await expect.element(detail).toHaveTextContent("Loaded");
  await expect
    .element(page.getByRole("button", { name: "Edit detail" }))
    .toBeEnabled();
  const original = detail.element();
  await page.getByRole("button", { name: "Refresh revision" }).click();
  await expect.element(detail).toHaveTextContent("Loaded");
  await expect
    .element(page.getByRole("button", { name: "Edit detail" }))
    .toBeDisabled();
  reads[1]!.reject(new Error("Read failed"));
  await expect.element(page.getByRole("alert")).toBeVisible();
  expect(detail.element()).toBe(original);
  await page.getByRole("button", { name: "Other Change" }).click();
  await expect.element(detail).not.toBeInTheDocument();
});
