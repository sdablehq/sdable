import { afterEach, expect, test } from "vitest";
import { cleanup, render } from "vitest-browser-react/pure";
import { ChangeDeletionDialog } from "./ChangeDeletionDialog";
import { locales } from "../../i18n/locales";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ChangeDeleteConfirmation } from "./projectActionScope";

afterEach(cleanup);

const change = changeFixture({ id: "c", projectId: "p", stage: "Draft" });

function state(impact: ChangeDeleteConfirmation["impact"], error?: string): ChangeDeleteConfirmation {
  return { change, status: "confirming", ...(impact ? { impact } : {}), ...(error ? { error } : {}) };
}

test("删除确认展示专项名称与完成后果", async () => {
  await render(<ChangeDeletionDialog state={state({ initiativeId: "initiative:a", title: "专项 Alpha", completes: true })}
    t={locales["zh-CN"]} english={false} onClose={() => {}} onConfirm={() => {}} />);
  await expect.poll(() => document.body.textContent).toContain("专项 Alpha");
  expect(document.body.textContent).toContain("使专项完成");
});

test("删除确认保留读取失败提示", async () => {
  await render(<ChangeDeletionDialog state={state({ initiativeId: "initiative:a", title: "专项 Alpha", completes: true }, "impact read failed")}
    t={locales["zh-CN"]} english={false} onClose={() => {}} onConfirm={() => {}} />);
  await expect.poll(() => document.body.textContent).toContain("impact read failed");
  expect(document.body.textContent).toContain("专项 Alpha");
});
