import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/ready-rework-dialog/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
async function mountReviewEditor(comments: {
  requirements: Record<string, string>;
  overall: string;
}) {
  await flushSync(() =>
    ((value) => {
      Object.assign(window, { comments: value });
    })(comments),
  );
  await mount();
}
test("Ready Rework keeps one draft through cancel, failed submit and a refreshed Running stage", async () => {
  await mountReviewEditor({
    requirements: { r3: "第三条的原有意见" },
    overall: "",
  });
  await expect
    .poll(
      () =>
        page.getBySelector(".change-review textarea,.change-review button")
          .length,
    )
    .toBe(0);
  await page.getByRole("button", { name: "返工", exact: false }).click();
  const dialog = page.getByRole("dialog", { name: "审阅意见", exact: false });
  await expect.element(dialog).toBeVisible();
  await expect
    .poll(() => dialog.getByRole("textbox", { exact: false }).length)
    .toBe(1);
  await expect
    .element(dialog.getBySelector(".change-review-dialog__items"))
    .toMatchTextContent("验收项 3");
  await expect
    .element(dialog.getBySelector(".change-review-dialog__items"))
    .not.toMatchTextContent("验收项 1");
  await dialog
    .getByRole("textbox", { name: "整体意见（可选）", exact: false })
    .fill("请补齐失败路径");
  await dialog
    .getByRole("button", { name: "关闭", exact: true })
    .last()
    .click();
  await page.getByRole("button", { name: "返工", exact: false }).click();
  await expect
    .element(
      dialog.getByRole("textbox", { name: "整体意见（可选）", exact: false }),
    )
    .toHaveValue("请补齐失败路径");
  await flushSync(() =>
    (() => {
      (window as any).refreshDraft();
      (window as any).failSave = true;
    })(),
  );
  await expect
    .element(
      dialog.getByRole("textbox", { name: "整体意见（可选）", exact: false }),
    )
    .toHaveValue("请补齐失败路径");
  await dialog
    .getByRole("button", { name: "提交全部意见并返工", exact: false })
    .click();
  await expect.element(dialog).toMatchTextContent("保存失败");
  expect(await (window as any).reworkCalls).toEqual([]);
  await flushSync(() =>
    (() => {
      (window as any).failSave = false;
    })(),
  );
  await dialog
    .getByRole("button", { name: "提交全部意见并返工", exact: false })
    .click();
  await expect.element(dialog).toMatchTextContent("Goal 启动失败");
  await expect
    .element(
      dialog.getByRole("textbox", { name: "整体意见（可选）", exact: false }),
    )
    .toHaveValue("请补齐失败路径");
  await flushSync(() =>
    (() => {
      (window as any).failRework = false;
    })(),
  );
  await dialog
    .getByRole("button", { name: "提交全部意见并返工", exact: false })
    .click();
  await expect.poll(() => dialog.length).toBe(0);
  await expect.element(page.getByTestId("stage")).toHaveTextContent("Running");
  expect(await (window as any).savedDraft.comments).toEqual({
    requirements: { r3: "第三条的原有意见" },
    overall: "请补齐失败路径",
  });
  expect(await (window as any).saveCalls).toBe(2);
  expect(
    await (window as any).reworkCalls.map(
      (change: { revision: number }) => change.revision,
    ),
  ).toEqual([7, 7]);
});
test("Ready opinions are edited only in Rework and saved drafts survive remount", async () => {
  await mountReviewEditor({
    requirements: { r3: "第三条的原有意见" },
    overall: "",
  });
  const reading = page.getBySelector(".change-review");
  await expect
    .poll(() => reading.getByRole("button", { exact: false }).length)
    .toBe(0);
  await expect
    .poll(() => reading.getByRole("textbox", { exact: false }).length)
    .toBe(0);
  await expect.element(reading).not.toMatchTextContent("第三条的原有意见");
  const trigger = page.getByRole("button", { name: "返工", exact: true });
  await trigger.click();
  const dialog = page.getByRole("dialog", { name: "审阅意见", exact: false });
  await expect
    .poll(() => dialog.getByRole("textbox", { exact: false }).length)
    .toBe(1);
  await expect
    .element(dialog.getBySelector(".change-review-dialog__items"))
    .toHaveTextContent("验收项验收项 3第三条的原有意见");
  expect(await (window as any).saveCalls).toBe(0);
  expect(await (window as any).reworkCalls).toEqual([]);
  await dialog
    .getByRole("textbox", { name: "整体意见（可选）", exact: false })
    .fill("需求 1：补充恢复证明；需求 2：说明限制。");
  await dialog.getByRole("button", { name: "保存意见", exact: true }).click();
  await expect
    .element(dialog.getByRole("status", { exact: false }))
    .toHaveTextContent("意见已保存");
  await expect.element(page.getByTestId("stage")).toHaveTextContent("Ready");
  expect(await (window as any).savedDraft.comments).toEqual({
    requirements: { r3: "第三条的原有意见" },
    overall: "需求 1：补充恢复证明；需求 2：说明限制。",
  });
  await dialog
    .getByRole("button", { name: "关闭", exact: true })
    .last()
    .click();
  await expect.element(trigger).toHaveFocus();
  await expect
    .poll(() => reading.getByRole("button", { exact: false }).length)
    .toBe(0);
  await flushSync(() => (window as any).remountReview());
  await trigger.click();
  await expect
    .element(
      dialog.getByRole("textbox", { name: "整体意见（可选）", exact: false }),
    )
    .toHaveValue("需求 1：补充恢复证明；需求 2：说明限制。");
  await expect
    .element(dialog.getBySelector(".change-review-dialog__items"))
    .toMatchTextContent("第三条的原有意见");
  expect(await (window as any).saveCalls).toBe(1);
  expect(await (window as any).reworkCalls).toEqual([]);
});
for (const input of [
  { name: "empty", overall: "", requirements: {} },
  { name: "whitespace", overall: " \n\t ", requirements: {} },
  {
    name: "requirement-only",
    overall: "",
    requirements: { r3: "第三条的原有意见" },
  },
] satisfies {
  name: string;
  overall: string;
  requirements: Record<string, string>;
}[]) {
  test(`Ready Rework accepts ${input.name} comments without requiring an overall comment`, async () => {
    await mountReviewEditor({
      requirements: input.requirements,
      overall: "",
    });
    await flushSync(() =>
      (() => {
        (window as any).failRework = false;
      })(),
    );
    await page.getByRole("button", { name: "返工", exact: true }).click();
    const dialog = page.getByRole("dialog", { name: "审阅意见", exact: false });
    const overall = dialog.getByRole("textbox", {
      name: "整体意见（可选）",
      exact: false,
    });
    await expect.element(overall).toBeVisible();
    if (input.overall) await overall.fill(input.overall);
    const submit = dialog.getByRole("button", {
      name: "提交全部意见并返工",
      exact: false,
    });
    await expect.element(submit).toBeEnabled();
    expect(await (window as any).reworkCalls).toEqual([]);
    await expect.element(page.getByTestId("stage")).toHaveTextContent("Ready");
    await submit.click();
    await expect.poll(() => dialog.length).toBe(0);
    await expect
      .element(page.getByTestId("stage"))
      .toHaveTextContent("Running");
    const saved = input.overall ? 1 : 0;
    expect(await (window as any).saveCalls).toBe(saved);
    expect(
      await (window as any).reworkCalls.map(
        (change: { revision: number }) => change.revision,
      ),
    ).toEqual([7]);
    expect(await (window as any).savedDraft.comments.requirements).toEqual(
      input.requirements,
    );
  });
}
test("Ready Rework waits for its draft and allows empty comments after a failed read is retried", async () => {
  await flushSync(() =>
    (() => {
      (window as any).pauseReviewRead = true;
    })(),
  );
  await mountReviewEditor({ requirements: {}, overall: "" });
  await page.getByRole("button", { name: "返工", exact: true }).click();
  const dialog = page.getByRole("dialog", { name: "审阅意见", exact: false });
  const submit = dialog.getByRole("button", {
    name: "提交全部意见并返工",
    exact: false,
  });
  await expect.element(submit).toBeDisabled();
  await flushSync(() =>
    (() => {
      (window as any).failReviewRead(Error("读取意见失败"));
    })(),
  );
  await expect.element(dialog).toMatchTextContent("读取意见失败");
  await expect.element(submit).toBeDisabled();
  expect(await (window as any).reworkCalls).toEqual([]);
  await flushSync(() =>
    (() => {
      (window as any).pauseReviewRead = false;
    })(),
  );
  await dialog.getByRole("button", { name: "重试", exact: true }).click();
  await expect
    .element(
      dialog.getByRole("textbox", { name: "整体意见（可选）", exact: false }),
    )
    .toHaveValue("");
  await expect.element(submit).toBeEnabled();
});
test("saved opinions remain readable after Accept without offering edits", async () => {
  await mountReviewEditor({
    requirements: { r3: "保留原意见" },
    overall: "已保存的整体意见",
  });
  await flushSync(() => (window as any).setReadyStage("Done"));
  await expect.element(page.getByTestId("stage")).toHaveTextContent("Done");
  await expect
    .element(page.getBySelector(".change-review"))
    .toMatchTextContent("保留原意见");
  await expect
    .element(page.getBySelector(".change-review"))
    .toMatchTextContent("已保存的整体意见");
  await expect
    .poll(() => page.getBySelector(".change-review textarea").length)
    .toBe(0);
  expect(await (window as any).saveCalls).toBe(0);
});
test("no saved opinions after Accept does not manufacture history or a failure", async () => {
  await mountReviewEditor({ requirements: {}, overall: "" });
  await flushSync(() =>
    (() => {
      (window as any).savedDraft = null;
      (window as any).setReadyStage("Done");
    })(),
  );
  await expect.element(page.getByTestId("stage")).toHaveTextContent("Done");
  await expect
    .poll(() => page.getBySelector(".change-review .error-projection").length)
    .toBe(0);
  await expect
    .poll(() => page.getBySelector(".change-review textarea").length)
    .toBe(0);
});
