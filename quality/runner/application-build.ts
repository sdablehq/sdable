import { isAbsolute, relative, resolve, sep, join } from "node:path";
import {
  APPLICATION_CONFIGURATION_FILE_ENV,
  BUILD_CONFIGURATION_DIGEST_ENV,
  BUILD_CONFIGURATION_FILE_ENV,
  buildContextEnvironment,
  readApplicationBuildContext,
  type ResolvedApplicationBuildContext,
} from "../../tooling/build/src/application-build-context.ts";
import type { FrozenMaterial } from "./types.ts";

export function applicationBuildRuntimeFiles(root: string, build: ResolvedApplicationBuildContext, includeNpmRegistry = false): string[] {
  const files = [build.contextFile, build.context.hostConfigurationFile, build.context.tauriConfigurationFile].map(file => {
    const local = relative(resolve(root), resolve(file));
    if (isAbsolute(local) || local === ".." || local.startsWith(`..${sep}`) ||
        !local.startsWith(`.runtime${sep}application-configuration${sep}`)) {
      throw new Error("Application build context must belong to the selected Run source");
    }
    return local;
  });
  if (includeNpmRegistry) files.push("apps/desktop/.runtime/sdable-npm-registry.mjs");
  return files;
}

export function frozenApplicationBuildEnvironment(
  material: Pick<FrozenMaterial, "directory"> & Partial<FrozenMaterial>,
  parent: NodeJS.ProcessEnv,
): NodeJS.ProcessEnv {
  const env = { ...parent };
  delete env[BUILD_CONFIGURATION_FILE_ENV];
  delete env[APPLICATION_CONFIGURATION_FILE_ENV];
  delete env[BUILD_CONFIGURATION_DIGEST_ENV];
  const contexts = (material.artifacts?.runtime ?? []).filter(item =>
    item.path.startsWith(".runtime/application-configuration/") && item.path.endsWith("/build-context.json"));
  if (contexts.length > 1) throw new Error("Run material contains multiple application build contexts");
  if (!contexts.length) return env;
  const contextFile = join(material.directory, contexts[0]!.path);
  const context = readApplicationBuildContext(contextFile);
  const expectedDirectory = resolve(contextFile, "..");
  if (resolve(context.hostConfigurationFile, "..") !== expectedDirectory ||
      resolve(context.tauriConfigurationFile, "..") !== expectedDirectory) {
    throw new Error("Frozen application build context points outside its configuration directory");
  }
  return buildContextEnvironment(env, { contextFile, context });
}
