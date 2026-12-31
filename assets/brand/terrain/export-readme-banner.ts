// From the repository root, run node assets/brand/terrain/export-readme-banner.ts [--check]
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { pathToFileURL } from "node:url";
import { exportBrand } from "./export.ts";

const repositoryRoot = resolve(import.meta.dirname, "../../..");
const desktopRoot = resolve(repositoryRoot, "apps/desktop");

const docs = resolve(repositoryRoot, "docs/assets");
const desktop = resolve(desktopRoot, "public/assets/brand");
const readme = resolve(docs, "sdable.svg");
const workspace = resolve(desktop, "workspace.svg");
const texture = resolve(desktop, "workspace@3x.png");
const check = process.argv.includes("--check");
exportBrand({
  readme,
  mark: resolve(desktop, "../icons/brand/sdable-mark-gradient-dark.svg"),
  lockup: resolve(repositoryRoot, "assets/brand/sdable-lockup.svg"),
  lockupWhite: resolve(repositoryRoot, "assets/brand/sdable-lockup-white.svg"),
  projects: resolve(desktop, "projects.svg"),
  guide: resolve(desktop, "guide.svg"),
  workspace,
}, check);

// Keep the expensive SVG masks out of WebKit's sidebar animation.
const crop = { width: 248, height: 60 };
const scale = 3;
if (check) {
  const png = readFileSync(texture);
  if (png.readUInt32BE(16) !== crop.width * scale || png.readUInt32BE(20) !== crop.height * scale || png[25] !== 6) {
    throw new Error("Expected a 3x RGBA workspace texture: " + texture);
  }
} else {
  const { chromium } = await import("playwright");
  const channel = process.env.SDABLE_BANNER_BROWSER_CHANNEL;
  const browser = await chromium.launch(channel ? { channel } : {});
  try {
    const sidebar = await browser.newPage({ viewport: crop, deviceScaleFactor: scale });
    await sidebar.goto(pathToFileURL(workspace).href);
    await sidebar.locator("svg").screenshot({ path: texture, omitBackground: true });
    if (!process.argv.includes("--workspace-only")) {
      const page = await browser.newPage({ viewport: { width: 1380, height: 424 }, deviceScaleFactor: 2 });
      await page.goto(pathToFileURL(readme).href);
      await page.locator("svg").screenshot({ path: resolve(docs, "readme-banner.png") });
    }
  } finally {
    await browser.close();
  }
}
