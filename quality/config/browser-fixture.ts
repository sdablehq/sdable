import { dirname, join } from "node:path";
import react from "@vitejs/plugin-react";
import { build as viteBuild, preview, type InlineConfig } from "vite";
import { mkdtemp, rm } from "node:fs/promises";
import { tmpdir } from "node:os";
import { fileURLToPath } from "node:url";
import { repositoryRoot } from "./test-paths.ts";

export async function buildBrowserFixture(
  entry: URL,
  options: Pick<InlineConfig, "define"> = {},
): Promise<string> {
  const result = await viteBuild({
    ...browserFixtureConfig(entry),
    ...options,
    define: { "process.env.NODE_ENV": '"production"', ...options.define },
    build: {
      write: false,
      minify: false,
      lib: { entry: fileURLToPath(entry), formats: ["iife"], name: "BrowserFixture" },
    },
  });
  const builds = Array.isArray(result) ? result : [result];
  const script = builds.flatMap(build => "output" in build ? build.output : [])
    .find(output => output.type === "chunk" && output.isEntry);
  if (!script || script.type !== "chunk") throw new Error("Browser fixture entry script missing");
  return script.code;
}

export function browserFixtureConfig(entry: URL): InlineConfig {
  return {
    configFile: false,
    root: dirname(fileURLToPath(entry)),
    define: { "import.meta.env.VITE_SDABLE_TEST_AUTOMATION": '"1"' },
    logLevel: "error",
    publicDir: join(repositoryRoot, "apps/desktop/public"),
    resolve: {
      conditions: ["worker", "module", "browser", "development|production"],
      alias: { "@desktop": join(repositoryRoot, "apps/desktop/src") },
      dedupe: ["react", "react-dom"],
    },
    plugins: [react()],
  };
}

export async function prepareBrowserFixture(config: InlineConfig) {
  const outDir = await mkdtemp(join(tmpdir(), "sdable-browser-fixture-"));
  try {
    await viteBuild({
      ...config,
      build: {
        ...config.build,
        outDir,
        emptyOutDir: true,
        minify: false,
        cssMinify: false,
      },
    });
    const server = await preview({
      configFile: false,
      root: config.root ?? repositoryRoot,
      logLevel: "error",
      build: { outDir },
      preview: { host: "127.0.0.1", port: 0, open: false },
    });
    return {
      resolvedUrls: server.resolvedUrls,
      async close() {
        try {
          await server.close();
        } finally {
          await rm(outDir, { recursive: true, force: true });
        }
      },
    };
  } catch (error) {
    await rm(outDir, { recursive: true, force: true });
    throw error;
  }
}
export type PreparedBrowserFixture = Awaited<
  ReturnType<typeof prepareBrowserFixture>
>;
