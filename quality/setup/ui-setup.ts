import { mkdirSync } from "node:fs";
import { join } from "node:path";
import type { TestProject } from "vitest/node";
import { ensureChromium } from "../material-inputs/browser-chromium.ts";
import { repositoryRoot } from "../config/test-paths.ts";

export default async function setup(project: TestProject) {
  await ensureChromium(repositoryRoot);
  let browser: import("playwright").BrowserServer | undefined;
  const cleanup = async () => {
    await browser?.close();
  };
  try {
    const { chromium } = await import("playwright");
    browser = await chromium.launchServer({ headless: true });
    const output = join(
      process.env.SDABLE_TEST_RESOURCE_DIR ??
        join(repositoryRoot, ".test-results"),
      "vitest-ui",
    );
    mkdirSync(output, { recursive: true });
    project.provide("uiBrowserEndpoint", browser.wsEndpoint());
    project.provide("uiOutputDirectory", output);
    return cleanup;
  } catch (error) {
    try {
      await cleanup();
    } catch (cleanupError) {
      throw new AggregateError(
        [error, cleanupError],
        "UI initialization and cleanup failed",
      );
    }
    throw error;
  }
}
