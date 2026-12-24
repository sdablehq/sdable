import { buildCommand } from "./package-manager.ts";
import { existsSync, readFileSync } from "node:fs";
import { mkdir, mkdtemp, rename, rm } from "node:fs/promises";
import { dirname, isAbsolute, join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { publishBuildOutput } from "@sdable/node-operations/publication";
import { withBuildOwner, writeBuildFileIfChanged } from "./build-cache.ts";
import {
  loadApplicationConfiguration,
  parseEnvironmentArguments,
} from "./application-configuration.ts";
import type { ApplicationEnvironment, LoadedApplicationConfiguration } from "./application-configuration-types.ts";

export const BUILD_CONFIGURATION_FILE_ENV = "SDABLE_BUILD_CONFIGURATION_FILE";
export const BUILD_CONFIGURATION_DIGEST_ENV = "SDABLE_BUILD_CONFIGURATION_DIGEST";
export const APPLICATION_CONFIGURATION_FILE_ENV = "SDABLE_APPLICATION_CONFIGURATION_FILE";

export interface ApplicationBuildContext {
  readonly schemaVersion: 1;
  readonly environment: ApplicationEnvironment;
  readonly inputDigest: string;
  readonly hostConfigurationFile: string;
  readonly tauriConfigurationFile: string;
  readonly configuration: LoadedApplicationConfiguration["configuration"];
  readonly tauriConfiguration: LoadedApplicationConfiguration["tauriConfiguration"];
}

export interface ResolvedApplicationBuildContext {
  readonly context: ApplicationBuildContext;
  readonly contextFile: string;
}

export function readApplicationBuildContext(path: string): ApplicationBuildContext {
  const value: unknown = JSON.parse(readFileSync(path, "utf8"));
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error("Invalid application build context");
  const context = value as Partial<ApplicationBuildContext>;
  if (context.schemaVersion !== 1 || !["test", "production"].includes(context.environment ?? "") ||
      !/^[a-f0-9]{64}$/.test(context.inputDigest ?? "") ||
      typeof context.hostConfigurationFile !== "string" || typeof context.tauriConfigurationFile !== "string" ||
      !context.configuration || !context.tauriConfiguration) {
    throw new Error("Invalid application build context");
  }
  const contextDirectory = dirname(resolve(path));
  return {
    ...context,
    hostConfigurationFile: isAbsolute(context.hostConfigurationFile)
      ? resolve(context.hostConfigurationFile)
      : resolve(contextDirectory, context.hostConfigurationFile),
    tauriConfigurationFile: isAbsolute(context.tauriConfigurationFile)
      ? resolve(context.tauriConfigurationFile)
      : resolve(contextDirectory, context.tauriConfigurationFile),
  } as ApplicationBuildContext;
}

export async function resolveApplicationBuildContext({
  repositoryRoot,
  args = [],
  parentEnvironment,
}: {
  readonly repositoryRoot: string;
  readonly args?: readonly string[];
  readonly parentEnvironment?: NodeJS.ProcessEnv;
}): Promise<{ readonly resolved: ResolvedApplicationBuildContext; readonly remainingArgs: string[] }> {
  const root = resolve(repositoryRoot);
  const inheritedFile = (parentEnvironment ?? process.env)[BUILD_CONFIGURATION_FILE_ENV];
  const inherited = inheritedFile ? readApplicationBuildContext(resolve(root, inheritedFile)) : undefined;
  const parsed = parseEnvironmentArguments([...args], {
    parentEnvironment: inherited?.environment,
    internal: Boolean(inherited),
  });
  const environment = parsed.environment;

  if (inherited) {
    if (inherited.environment !== environment) throw new Error("Child application command conflicts with its parent environment");
    return {
      resolved: { context: inherited, contextFile: resolve(root, inheritedFile!) },
      remainingArgs: [...parsed.args],
    };
  }

  const loaded = await loadApplicationConfiguration({ repositoryRoot: root, environment });
  const directory = join(root, ".runtime", "application-configuration", environment, loaded.inputDigest);
  const contextFile = join(directory, "build-context.json");
  const hostConfigurationFile = join(directory, "host.json");
  const tauriConfigurationFile = join(directory, "tauri.json");
  const context: ApplicationBuildContext = Object.freeze({
    schemaVersion: 1,
    environment,
    inputDigest: loaded.inputDigest,
    hostConfigurationFile,
    tauriConfigurationFile,
    configuration: loaded.configuration,
    tauriConfiguration: loaded.tauriConfiguration,
  });

  await withBuildOwner(join(root, ".runtime", ".application-configuration-publish"), async () => {
    if (existsSync(contextFile)) {
      const existing = readApplicationBuildContext(contextFile);
      if (existing.inputDigest !== context.inputDigest ||
          existing.hostConfigurationFile !== hostConfigurationFile ||
          existing.tauriConfigurationFile !== tauriConfigurationFile) {
        throw new Error("Application configuration output identity conflict");
      }
      await writeBuildFileIfChanged(contextFile, `${JSON.stringify({
        ...existing,
        hostConfigurationFile: "host.json",
        tauriConfigurationFile: "tauri.json",
      }, null, 2)}\n`, { mode: 0o644 });
      return;
    }
    const outputParent = dirname(directory);
    await mkdir(outputParent, { recursive: true });
    if (existsSync(directory)) await rm(directory, { recursive: true, force: true });
    const staging = await mkdtemp(join(outputParent, ".application-configuration-"));
    try {
      publishBuildOutput(join(staging, "host.json"), `${JSON.stringify(loaded.hostConfiguration, null, 2)}\n`, { mode: "createNew" });
      publishBuildOutput(join(staging, "tauri.json"), `${JSON.stringify(loaded.tauriConfiguration, null, 2)}\n`, { mode: "createNew" });
      const stagedContext = { ...context,
        hostConfigurationFile: "host.json",
        tauriConfigurationFile: "tauri.json",
      };
      publishBuildOutput(join(staging, "build-context.json"), `${JSON.stringify(stagedContext, null, 2)}\n`, { mode: "createNew" });
      await rename(staging, directory);
    } catch (error) {
      await rm(staging, { recursive: true, force: true });
      throw error;
    }
  });
  return { resolved: { context, contextFile }, remainingArgs: [...parsed.args] };
}

export function buildContextEnvironment(
  parent: NodeJS.ProcessEnv,
  resolved: ResolvedApplicationBuildContext,
): NodeJS.ProcessEnv {
  return {
    ...parent,
    [BUILD_CONFIGURATION_FILE_ENV]: resolved.contextFile,
    [BUILD_CONFIGURATION_DIGEST_ENV]: resolved.context.inputDigest,
    [APPLICATION_CONFIGURATION_FILE_ENV]: resolved.context.hostConfigurationFile,
  };
}

export function appendTauriConfiguration(args: readonly string[], context: ApplicationBuildContext): string[] {
  const separator = args.indexOf("--");
  if (separator < 0) return [...args, "--config", context.tauriConfigurationFile];
  return [...args.slice(0, separator), "--config", context.tauriConfigurationFile, ...args.slice(separator)];
}

export function joinArtifactUrl(baseUrl: string, ...segments: readonly string[]): string {
  const base = new URL(baseUrl);
  if (!base.pathname.endsWith("/")) base.pathname += "/";
  return new URL(segments.map(segment => encodeURIComponent(segment)).join("/"), base).href;
}

export function applicationBuildContextFromEnvironment(
  env: NodeJS.ProcessEnv = process.env,
): { readonly context: ApplicationBuildContext; readonly contextFile: string } {
  const path = env[BUILD_CONFIGURATION_FILE_ENV];
  if (!path) throw new Error("Missing application build context");
  return { context: readApplicationBuildContext(path), contextFile: resolve(path) };
}

export function runCommand(command: string, args: readonly string[], env: NodeJS.ProcessEnv): number {
  const invocation = buildCommand(command, args, env);
  const result = spawnSync(invocation.command, invocation.args, { env, stdio: "inherit" });
  if (result.error) throw result.error;
  return result.status ?? 1;
}

async function runBuildCommandLine(): Promise<void> {
  const repositoryRoot = fileURLToPath(new URL("../../..", import.meta.url));
  const { resolved, remainingArgs } = await resolveApplicationBuildContext({
    repositoryRoot,
    args: process.argv.slice(2),
  });
  const [mode, ...invocation] = remainingArgs;
  if (mode !== "run" && mode !== "sequence") {
    throw new Error("Usage: application-build-context.ts run COMMAND [ARG...] | sequence COMMAND [ARG...] --then COMMAND [ARG...]");
  }
  const env = buildContextEnvironment(process.env, resolved);
  const commands = mode === "run"
    ? [invocation]
    : invocation.join("\0").split("\0--then\0").map(command => command ? command.split("\0") : []);
  if (!commands.length || commands.some(command => !command[0])) throw new Error("Build command is empty");
  for (const [command, ...args] of commands) {
    const status = runCommand(command!, args, env);
    if (status !== 0) {
      process.exitCode = status;
      return;
    }
  }
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await runBuildCommandLine();
}
