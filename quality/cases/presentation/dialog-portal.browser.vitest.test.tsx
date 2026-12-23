import "../../fixtures/browser/browser-component";
import { expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { mountFixture } from "./fixtures/dialog-portal/entry";
import "../../../apps/desktop/src/styles/app.scss";
import "../../../apps/desktop/src/styles/appearance.scss";
async function mount() {
  const fixtureContainer = document.body.appendChild(
    document.createElement("div"),
  );
  fixtureContainer.id = "root";
  await mountFixture(fixtureContainer);
}
test("Git dialog keeps Close reachable while scrolling and closes with its owner", async () => {
  const viewport = { width: 1000, height: 720 };
  await page.viewport(viewport.width, viewport.height);
  await mount();
  await page.getByRole("button", { name: "Check Git", exact: true }).click();
  const open = page.getBySelector(".change-git-summary > button");
  await open.click();
  const layer = page.getBySelector("body > .dialog-layer");
  await expect.poll(() => layer.length).toBe(1);
  const bounds = await layer.element().getBoundingClientRect();
  expect(bounds).toMatchObject({ x: 0, y: 0, ...viewport });
  const close = page.getByRole("button", { name: "Close", exact: true });
  const assertClose = async () => {
    const box = (await close.element().getBoundingClientRect())!;
    expect(box.y).toBeGreaterThanOrEqual(0);
    expect(box.y + box.height).toBeLessThanOrEqual(viewport.height);
    expect(
      await ((element) => {
        const r = element.getBoundingClientRect();
        return element.contains(
          document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2),
        );
      })(close.element()),
    ).toBe(true);
  };
  await assertClose();
  await flushSync(() =>
    ((element) => {
      element.scrollTop = element.scrollHeight;
    })(page.getBySelector(".change-git-graph").element()),
  );
  await expect(
    page.getByText("Commit 99", { exact: false }),
  ).toBeInViewport();
  await assertClose();
  await close.click();
  await expect.poll(() => layer.length).toBe(0);
  await open.click();
  await expect.poll(() => layer.length).toBe(1);
  await flushSync(() => (window as any).unmountOwner());
  await expect.poll(() => layer.length).toBe(0);
});
test("Git commit identities read as 8 characters and copy the full value", async () => {
  await mount();
  await page.getByRole("button", { name: "Check Git", exact: true }).click();
  await page.getBySelector(".change-git-summary > button").click();
  const short = page.getBySelector(".change-git-graph > li:first-child .change-git-graph__message small");
  await expect.poll(() => short.element().textContent).toBe("00000000");
  await page.getByRole("button", { name: "Copy commit 00000000", exact: true }).click();
  expect(await navigator.clipboard.readText()).toBe("0".repeat(40));
});

test("shared portal preserves disabled close and removes owner layers", async () => {
  await mount();
  await flushSync(() => (window as any).openLocked());
  await expect
    .element(page.getByRole("button", { name: "Locked close", exact: false }))
    .toBeDisabled();
  await userEvent.keyboard("{Escape}");
  await expect
    .poll(() => page.getBySelector("body > .dialog-layer").length)
    .toBe(1);
  await flushSync(() => (window as any).unmountOwner());
  await expect.poll(() => page.getBySelector(".dialog-layer").length).toBe(0);
});
