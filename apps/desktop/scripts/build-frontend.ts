import { mkdtemp, rm } from "node:fs/promises";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import { syncBuildTreeIfChanged, withBuildOwner } from "../../../tooling/build/src/build-cache.ts";
import { debugFrontendEnvironment, debugFrontendOutput } from "./frontend-output.ts";

const repositoryRoot = fileURLToPath(new URL("..", import.meta.url));

export async function buildFrontend(root = repositoryRoot, output = "dist"): Promise<{
  written: number;
  removed: number;
  modeUpdated: number;
}> {
  const projectRoot = resolve(root);
  const owner = output === debugFrontendOutput ? ".frontend-debug-dist" : ".frontend-dist";
  return withBuildOwner(join(projectRoot, ".runtime", owner), async () => {
    const temporary = await mkdtemp(join(projectRoot, ".runtime/.frontend-build-"));
    try {
      await build({ root: projectRoot, build: { outDir: temporary, emptyOutDir: true } });
      return await syncBuildTreeIfChanged(temporary, join(projectRoot, output));
    } finally {
      await rm(temporary, { recursive: true, force: true });
    }
  });
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  if (process.argv.length > 2) throw new Error("build-frontend does not accept CLI arguments");
  const output = process.env[debugFrontendEnvironment] === "1" ? debugFrontendOutput : "dist";
  await buildFrontend(repositoryRoot, output);
}
