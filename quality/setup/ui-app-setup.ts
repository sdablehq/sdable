import { mkdtemp, readFile, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { build, preview, type PreviewServer } from "vite";
import type { TestProject } from "vitest/node";
import { desktopRoot } from "../config/test-paths.ts";

export default async function setup(project: TestProject) {
  const directory = await mkdtemp(join(tmpdir(), "sdable-preview-app-"));
  let server: PreviewServer | undefined;
  const cleanup = async () => {
    try {
      await server?.close();
    } finally {
      await rm(directory, { recursive: true, force: true });
    }
  };
  try {
    const previous = process.env.VITE_SDABLE_TEST_AUTOMATION;
    process.env.VITE_SDABLE_TEST_AUTOMATION = "1";
    try {
      await build({
        root: desktopRoot,
        mode: "production",
        logLevel: "error",
        build: { outDir: directory, emptyOutDir: true },
      });
    } finally {
      if (previous === undefined) delete process.env.VITE_SDABLE_TEST_AUTOMATION;
      else process.env.VITE_SDABLE_TEST_AUTOMATION = previous;
    }
    const html = await readFile(join(directory, "index.html"), "utf8");
    const stylesheets = [...html.matchAll(/<link\b[^>]*>/g)]
      .map(([tag]) => tag.includes('rel="stylesheet"')
        ? tag.match(/\bhref="([^"]+)"/)?.[1] : undefined)
      .filter((href): href is string => Boolean(href));
    if (!stylesheets.length) throw new Error("Built application has no linked production stylesheet");
    const styles = await Promise.all(stylesheets.map(href =>
      readFile(join(directory, href.slice(1)), "utf8"),
    ));
    server = await preview({
      configFile: false,
      root: desktopRoot,
      logLevel: "error",
      build: { outDir: directory },
      preview: { host: "127.0.0.1", port: 0, open: false },
    });
    project.provide("uiApplicationDirectory", directory);
    project.provide("uiApplicationUrl", server.resolvedUrls!.local[0]!);
    project.provide("uiApplicationStyles", styles.join("\n"));
    return cleanup;
  } catch (error) {
    try {
      await cleanup();
    } catch (cleanupError) {
      throw new AggregateError([error, cleanupError], "App initialization and cleanup failed");
    }
    throw error;
  }
}
