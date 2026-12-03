import { mkdir, readFile } from "node:fs/promises";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import type { ApplicationBuildContext } from "./application-build-context.ts";

export async function runLocalRegistry(repositoryRoot: string, context: ApplicationBuildContext): Promise<number> {
  if (context.environment !== "test") throw new Error("Local Registry service requires test configuration");
  await mkdir(join(repositoryRoot, ".runtime/local-delivery/registry"), { recursive: true });
  const declaration = JSON.parse(await readFile(join(repositoryRoot, "tooling/build/node_modules/verdaccio/package.json"), "utf8")) as { bin: string };
  const executable = resolve(repositoryRoot, "tooling/build/node_modules/verdaccio", declaration.bin);
  const result = spawnSync(process.execPath, [executable, "--config", join(repositoryRoot, "config/local-registry.yaml"),
    "--listen", context.configuration.connectors.npmRegistry], { cwd: repositoryRoot, stdio: "inherit", env: { ...process.env, NO_UPDATE_NOTIFIER: "1" } });
  if (result.error) throw result.error;
  return result.status ?? 1;
}
