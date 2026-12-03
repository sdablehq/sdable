import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { render } from "vitest-browser-react/pure";
import { ActivityItem } from "../../../apps/desktop/src/features/chat/AssistantActivity";
import type { ActivityItemData } from "../../../apps/desktop/src/features/chat/activityParts";
import { zhCN } from "../../../apps/desktop/src/i18n/locales/zh-CN";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function renderDetails(long = false) {
  const items: ActivityItemData[] = [
    {
      current: false,
      activityKind: null,
      text: null,
      parentToolName: null,
      id: "read",
      kind: "toolCall",
      status: "complete",
      toolName: "Read context",
      toolData: { name: "mcp.sdable.sdable_read_context", kind: "read" },
      arguments: JSON.stringify({
        ref: "context/catalog",
        version: "v12",
        offset: 0,
      }),
      result: JSON.stringify(
        long
          ? { output: "Long output ".repeat(80) + "END_MARKER" }
          : {
              result: {
                structuredContent: {
                  version: "v12",
                  count: 3,
                  items: [
                    { title: "当前 Change", ref: "change/current" },
                    { title: "验证要求", ref: "requirements" },
                    { title: "预览服务", ref: "preview/services" },
                  ],
                  hasMore: false,
                },
              },
            },
      ),
    },
    {
      current: false,
      activityKind: null,
      text: null,
      parentToolName: null,
      id: "error",
      kind: "toolCall",
      status: "incomplete",
      toolName: "Capture preview",
      toolData: {
        name: "mcp__sdable__sdable_read_preview_services",
        kind: "execute",
      },
      arguments: JSON.stringify({}),
      result: JSON.stringify({
        error: {
          code: "PreviewNotReady",
          message: "预览服务尚未就绪，请检查服务状态。",
        },
      }),
    },
  ];
  return render(
    <div
      className="assistant-thread"
      style={{ maxWidth: 900, margin: "24px auto", minHeight: 600 }}
    >
      <div className="assistant-thread__viewport">
        <article className="assistant-message">
          {items.map((item) => (
            <ActivityItem key={item.id} item={item} copy={zhCN} />
          ))}
        </article>
      </div>
    </div>,
  );
}
test("structured details preserve raw values and failure diagnostics", async () => {
  await page.viewport(1000, 800);
  const { container } = await renderDetails();
  const items = container.querySelectorAll<HTMLElement>(
    '.assistant-activity__item[data-kind="toolCall"]',
  );
  expect(items[0]!.querySelector(".tool-details")).toBeNull();
  await userEvent.click(items[0]!.querySelector(":scope > summary")!);
  await expect
    .element(page.getByRole("region", { name: "结果" }))
    .toMatchTextContent("v12");
  expect(items[0]!.querySelector(".tool-details__raw")).not.toHaveAttribute(
    "open",
  );
  await userEvent.click(items[1]!.querySelector(":scope > summary")!);
  await expect.element(items[1]!).toMatchTextContent("PreviewNotReady");
  await page
    .elementLocator(items[0]!)
    .getByText("原始数据", { exact: true })
    .click();
  await expect
    .element(
      page
        .elementLocator(items[0]!)
        .getBySelector(".tool-details__raw pre")
        .filter({ hasText: "structuredContent" }),
    )
    .toBeVisible();
});
test("long output remains compact and can be expanded with the keyboard", async () => {
  const { container } = await renderDetails(true);
  const item = container.querySelector<HTMLElement>('[data-kind="toolCall"]')!;
  await userEvent.click(item.querySelector(":scope > summary")!);
  const text = item.querySelector<HTMLElement>(".tool-details__text")!;
  expect(text).not.toHaveAttribute("open");
  expect(text.querySelector("pre")).not.toBeVisible();
  text.querySelector<HTMLElement>("summary")!.focus();
  await userEvent.keyboard("{Enter}");
  await expect.element(text.querySelector("pre")!).toBeVisible();
  expect(text.querySelector("pre")!).toMatchTextContent("END_MARKER");
  expect(document.documentElement.scrollWidth).toBeLessThanOrEqual(
    window.innerWidth,
  );
});
