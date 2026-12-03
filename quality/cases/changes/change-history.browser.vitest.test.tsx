import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/change-history/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
const url = "http://fixture.test";
async function mount(search = "") {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer, search);
}
test("raw source stays readable across bounded pages", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".execution-decisions__track > .execution-decisions__event",
        ).length,
    )
    .toBe(1);
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(30);
  await page
    .getBySelector(".execution-decisions__raw-event")
    .first()
    .getByRole("button", { name: /原始事件 #/, exact: false })
    .click();
  await expect
    .element(page.getBySelector(".execution-decisions__raw-event").first())
    .toMatchTextContent("按原始决定处理");
  await page
    .getByRole("button", { name: "加载更多记录", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(35);
});
test("locale, refresh, and view switching preserve the selected timeline node and keyboard focus", async () => {
  await mount(
    new URL(url + "?group&action-summary", "http://fixture.test").search,
  );
  const action = page.getBySelector(
    '.execution-decisions__event[data-node-id="action:action-1"]',
  );
  const button = action.getByRole("button", {
    name: "查看过程与原件",
    exact: false,
  });
  await expect.element(button).toBeVisible();
  button.element().focus();
  await userEvent.keyboard("{Enter}");
  await expect
    .element(
      action.getByRole("button", { name: "收起过程与原件", exact: false }),
    )
    .toHaveFocus();
  await flushSync(() =>
    (() => {
      const fixture = (window as any).fixture;
      fixture.revision = 1;
      document.dispatchEvent(new Event("visibilitychange"));
    })(),
  );
  await expect
    .element(
      action.getByRole("button", { name: "收起过程与原件", exact: false }),
    )
    .toBeVisible();
  await flushSync(() => (window as any).fixture.setLocale("en-US"));
  await expect
    .element(
      action.getByRole("button", {
        name: "Hide process and originals",
        exact: false,
      }),
    )
    .toHaveFocus();
  await page.getByRole("button", { name: "Raw events", exact: false }).click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(30);
  await page.getByRole("button", { name: "Timeline", exact: false }).click();
  await expect
    .element(
      action.getByRole("button", {
        name: "Hide process and originals",
        exact: false,
      }),
    )
    .toBeVisible();
});
test("a raw-only page keeps bounded continuation and the original events", async () => {
  await mount(new URL(url + "?no-main", "http://fixture.test").search);
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".execution-decisions__track > .execution-decisions__event",
        ).length,
    )
    .toBe(0);
  await expect
    .element(page.getBySelector(".execution-decisions"))
    .toMatchTextContent("现存事件没有主线节点，可在原始事件中阅读");
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(30);
  await page
    .getByRole("button", { name: "加载更多记录", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(35);
  await page.getByRole("button", { name: "主线", exact: true }).click();
  await expect
    .poll(
      () =>
        page.getBySelector(
          ".execution-decisions__track > .execution-decisions__event",
        ).length,
    )
    .toBe(0);
});
test("current history reads the saved author summary without inventing admission facts", async () => {
  await mount(new URL(url + "?material", "http://fixture.test").search);
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await page
    .getBySelector(".execution-decisions__raw-event")
    .nth(1)
    .getByRole("button", { name: /原始事件 #/, exact: false })
    .click();
  await expect
    .element(page.getByText("新作者摘要", { exact: true }))
    .toBeVisible();
  await expect
    .poll(
      () =>
        page.getByRole("region", { name: "历史证明事实", exact: false }).length,
    )
    .toBe(0);
});
test("a Delete invalidates the cursor, clears old pages, and reloads the terminal event", async () => {
  await mount(new URL(url, "http://fixture.test").search);
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(30);
  await flushSync(() =>
    (() => {
      (window as any).fixture.version = 2;
    })(),
  );
  await page
    .getByRole("button", { name: "加载更多记录", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(1);
  await page.getByRole("button", { name: "主线", exact: true }).click();
  await expect
    .element(page.getBySelector(".execution-decisions__event"))
    .toMatchTextContent("删除 Change");
  await expect
    .element(page.getBySelector(".execution-decisions"))
    .not.toMatchTextContent("Human 决策");
});
test("a saved empty Draft field remains distinguishable from an omitted event", async () => {
  await mount(new URL(url + "?short", "http://fixture.test").search);
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__raw-event").length)
    .toBe(2);
  await page
    .getBySelector(".execution-decisions__raw-event")
    .nth(1)
    .getByRole("button", { name: /原始事件 #/, exact: false })
    .click();
  await expect
    .element(page.getBySelector(".execution-decisions__raw-event").nth(1))
    .toMatchTextContent("描述");
  await expect
    .element(page.getBySelector(".execution-decisions__raw-event").nth(1))
    .toMatchTextContent("已清空");
});
test("other supported Draft events retain readable documents and Requirement Markdown", async () => {
  await mount(new URL(url + "?draft-documents", "http://fixture.test").search);
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  const event = page.getBySelector(".execution-decisions__raw-event").nth(1);
  await event.getByRole("button", { name: /原始事件 #/, exact: false }).click();
  await expect
    .element(
      event.getByRole("heading", { name: "Prior proposal", exact: false }),
    )
    .toBeVisible();
  await expect.element(event).toMatchTextContent("prior-spec");
  await expect
    .element(
      event
        .getBySelector("strong")
        .filter({ hasText: "Prior requirement content" }),
    )
    .toBeVisible();
});
test("historical Definition uses its recorded documents after the current Change changes", async () => {
  await mount(new URL(url + "?definition", "http://fixture.test").search);
  await page.getByRole("button", { name: "原始事件", exact: true }).click();
  await page
    .getBySelector(".execution-decisions__raw-event")
    .nth(1)
    .getByRole("button", { name: /原始事件 #/, exact: false })
    .click();
  const body = page.getBySelector(".execution-decisions__raw-event").nth(1);
  await expect
    .element(body.getByRole("heading", { name: "历史原始说明", exact: false }))
    .toBeVisible();
  await expect.element(body).toMatchTextContent("Old proposal");
  await expect.element(body).toMatchTextContent("old-capability");
  await flushSync(() =>
    (() => {
      (window as any).fixture.revision = 1;
      document.dispatchEvent(new Event("visibilitychange"));
    })(),
  );
  await expect.element(body).toMatchTextContent("历史原始说明");
});
test("main next-page failure preserves content and retries only the failed cursor", async () => {
  await mount(new URL(url + "?many", "http://fixture.test").search);
  await expect
    .poll(() => page.getBySelector(".execution-decisions__event").length)
    .toBe(30);
  await flushSync(() =>
    (() => {
      (window as any).fixture.failMain = true;
    })(),
  );
  await page
    .getByRole("button", { name: "加载更多记录", exact: false })
    .click();
  await expect
    .element(
      page
        .getBySelector(".error-projection")
        .filter({ hasText: "Main next page failed" }),
    )
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__event").length)
    .toBe(30);
  await page.getByRole("button", { name: "重试本页", exact: false }).click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__event").length)
    .toBe(60);
  await page
    .getByRole("button", { name: "加载更多记录", exact: false })
    .click();
  await expect
    .poll(() => page.getBySelector(".execution-decisions__event").length)
    .toBe(65);
});
test("steps and members paginate independently and keep local failures", async () => {
  await mount(new URL(url + "?group&members", "http://fixture.test").search);
  const card = page.getBySelector(".execution-decisions__card");
  const steps = card.getBySelector("[data-step-id]");
  const members = card.getBySelector(".execution-decisions__sources > button");
  const stepFailure = card
    .getBySelector(".error-projection")
    .filter({ hasText: "Step next page failed" });
  const memberFailure = card
    .getBySelector(".error-projection")
    .filter({ hasText: "Member next page failed" });
  await card
    .getByRole("button", { name: "查看过程与原件", exact: false })
    .click();
  await expect.poll(() => steps.length).toBe(30);
  await expect.poll(() => members.length).toBe(30);
  await flushSync(() =>
    (() => {
      (window as any).fixture.failSteps = true;
      (window as any).fixture.failMembers = true;
    })(),
  );
  await card
    .getByRole("button", { name: "加载更多步骤", exact: false })
    .click();
  await expect.element(stepFailure).toBeVisible();
  await card
    .getByRole("button", { name: "加载更多成员", exact: false })
    .click();
  await expect.element(memberFailure).toBeVisible();
  await card
    .getByRole("button", { name: "重试本页", exact: false })
    .first()
    .click();
  await expect.poll(() => steps.length).toBe(60);
  await expect.poll(() => stepFailure.length).toBe(0);
  await expect.element(memberFailure).toBeVisible();
  await card.getByRole("button", { name: "重试本页", exact: false }).click();
  await expect.poll(() => members.length).toBe(60);
  await expect.poll(() => memberFailure.length).toBe(0);
});
test("summary update keeps the Detail scroll anchor", async () => {
  await mount(new URL(url + "?many", "http://fixture.test").search);
  const nodes = page.getBySelector(".execution-decisions__event");
  await expect.poll(() => nodes.length).toBe(30);
  await nodes
    .first()
    .getByRole("button", { name: "查看过程与原件", exact: false })
    .click();
  const anchor = nodes.nth(8);
  await anchor.element().scrollIntoView();
  const offset = () =>
    ((el) =>
      el.getBoundingClientRect().top -
      el.closest(".stage-book__page-scroll")!.getBoundingClientRect().top)(
      anchor.element(),
    );
  const before = await offset();
  await flushSync(() =>
    (() => {
      const f = (window as any).fixture;
      f.extra = true;
      f.revision = 1;
      document.dispatchEvent(new Event("visibilitychange"));
    })(),
  );
  await expect.element(nodes.first()).toMatchTextContent("原始依据更新");
  expect(Math.abs((await offset()) - before)).toBeLessThan(2);
});
test("refresh preserves unread child cursors and updates the visible previously loaded step page", async () => {
  await mount(new URL(url + "?growing", "http://fixture.test").search);
  await flushSync(() =>
    (() => {
      const f = (window as any).fixture;
      f.stepCount = 65;
      f.memberCount = 65;
      f.bumpChangeRevision();
    })(),
  );
  const card = page.getBySelector(".execution-decisions__card");
  await card
    .getByRole("button", { name: "查看过程与原件", exact: false })
    .click();
  await expect.poll(() => card.getBySelector("[data-step-id]").length).toBe(30);
  await expect
    .poll(
      () => card.getBySelector(".execution-decisions__sources > button").length,
    )
    .toBe(30);
  await flushSync(() =>
    (() => {
      document.dispatchEvent(new Event("visibilitychange"));
    })(),
  );
  await card
    .getByRole("button", { name: "加载更多步骤", exact: false })
    .click();
  await card
    .getByRole("button", { name: "加载更多成员", exact: false })
    .click();
  await expect.poll(() => card.getBySelector("[data-step-id]").length).toBe(60);
  await expect
    .poll(
      () => card.getBySelector(".execution-decisions__sources > button").length,
    )
    .toBe(60);
  const step = card.getBySelector("[data-step-id]").nth(50);
  step.element().scrollIntoView({ block: "center", behavior: "instant" });
  await expect.element(step).toBeInViewport();
  await flushSync(() =>
    (() => {
      const f = (window as any).fixture;
      f.revision = 1;
      f.bumpChangeRevision();
    })(),
  );
  await expect.element(step).toMatchTextContent("失败");
  await expect.poll(() => card.getBySelector("[data-step-id]").length).toBe(60);
  await expect
    .element(card.getByRole("button", { name: "加载更多步骤", exact: false }))
    .toBeVisible();
});
