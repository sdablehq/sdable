import { expect, type Locator } from "@playwright/test";

export const processToggleSelector = "button.assistant-process-control[aria-expanded][aria-controls]";

export async function controlledProcessRows(toggle: Locator): Promise<Locator> {
  await expect(toggle).toHaveAttribute("aria-controls", /\S/);
  const ids = (await toggle.getAttribute("aria-controls"))!.trim().split(/\s+/);
  expect(new Set(ids).size).toBe(ids.length);
  const rows = ids.map(id => toggle.page().locator(`id=${id}`))
    .reduce((all, row) => all.or(row));
  await expect(rows).toHaveCount(ids.length);
  return rows;
}

export async function expectProcessExpanded(toggle: Locator, expanded: boolean): Promise<void> {
  await expect(toggle).toHaveAttribute("aria-expanded", String(expanded));
  const rows = await controlledProcessRows(toggle);
  for (const row of await rows.all()) {
    if (expanded) await expect(row).toBeVisible();
    else await expect(row).toBeHidden();
  }
}
