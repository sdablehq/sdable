import { pathToFileURL } from "node:url";
import { findDesktopTarget, productionFeedTarget } from "./desktop-target.ts";
import { readFile } from "node:fs/promises";
import { isAbsolute, join, resolve } from "node:path";
import { hasErrorCode } from "@sdable/node-operations/error-diagnostics";
import { digestBuildInputs } from "./build-cache.ts";
import { ApplicationConfigurationError } from "./application-configuration-errors.ts";
import { resolveConfigurationDomains } from "./application-configuration-domains.ts";
import { validateConfigurationStructure } from "./application-configuration-schema.ts";
import type {
  ApplicationEnvironment, ConfigurationInputReader, HostApplicationConfiguration,
  LoadedApplicationConfiguration, TauriConfigurationOverlay,
} from "./application-configuration-types.ts";

export * from "./application-configuration-types.ts";
export { ApplicationConfigurationError } from "./application-configuration-errors.ts";

export function parseEnvironmentArguments(
  args: readonly string[],
  options: { readonly parentEnvironment?: ApplicationEnvironment | undefined; readonly internal?: boolean } = {},
): { readonly environment: ApplicationEnvironment; readonly args: readonly string[] } {
  function reject(): never {
    throw new ApplicationConfigurationError({
      environment: isEnvironment(options.parentEnvironment) ? options.parentEnvironment : "unselected", field: "environment", source: "arguments", reason: "environment_argument",
    });
  }
  if (options.parentEnvironment !== undefined && !isEnvironment(options.parentEnvironment)) reject();
  if (options.internal && options.parentEnvironment === undefined) reject();
  let explicit: ApplicationEnvironment | undefined;
  const remaining: string[] = [];
  for (let index = 0; index < args.length; index++) {
    const argument = args[index]!;
    if (argument === "--") { remaining.push(...args.slice(index)); break; }
    if (argument !== "--env" && !argument.startsWith("--env=")) { remaining.push(argument); continue; }
    const value = argument === "--env" ? args[++index] : argument.slice("--env=".length);
    if (!isEnvironment(value) || (explicit !== undefined && explicit !== value)) reject();
    explicit = value;
  }
  if (explicit !== undefined && options.parentEnvironment !== undefined && explicit !== options.parentEnvironment) reject();
  return Object.freeze({
    environment: explicit ?? options.parentEnvironment ?? "test",
    args: Object.freeze(remaining),
  });
}

const fileReader: ConfigurationInputReader = {
  async readText(path) {
    try { return await readFile(path, "utf8"); }
    catch (error) { if (hasErrorCode(error, "ENOENT")) return undefined; throw error; }
  },
};
const localFields = new Set([
  "delivery.tilt.catalogUrl", "delivery.preview.catalogUrl", "updater.endpoint",
  "publishing.tilt.artifactBaseUrl", "publishing.preview.artifactBaseUrl", "publishing.updater.artifactBaseUrl",
]);

export async function loadApplicationConfiguration({ repositoryRoot, environment, inputReader = fileReader, target = findDesktopTarget() }: {
  readonly target?: ReturnType<typeof findDesktopTarget>;
  readonly repositoryRoot: string;
  readonly environment: ApplicationEnvironment;
  readonly inputReader?: ConfigurationInputReader;
}): Promise<LoadedApplicationConfiguration> {
  if (!isEnvironment(environment)) {
    throw new ApplicationConfigurationError({ environment: "unselected", field: "environment", source: "arguments", reason: "environment_argument" });
  }
  if (!isAbsolute(repositoryRoot)) {
    throw new ApplicationConfigurationError({ environment, field: "repositoryRoot", source: "arguments", reason: "source_invalid" });
  }
  const root = resolve(repositoryRoot);
  const defaults = "config/defaults.json";
  const profile = `config/environments/${environment}.json`;
  const local = "config/environments/test.local.json";
  const sources: Record<string, string> = {};

  async function input(source: string, kind: "defaults" | "layer", optional = false): Promise<Record<string, unknown> | undefined> {
    let text: string | undefined;
    try { text = await inputReader.readText(join(root, source)); }
    catch {
      throw new ApplicationConfigurationError({ environment, field: "configuration", source, reason: "input_unreadable" });
    }
    if (text === undefined) {
      if (optional) return undefined;
      throw new ApplicationConfigurationError({ environment, field: "configuration", source, reason: "input_missing" });
    }
    let value: unknown;
    try { value = JSON.parse(text); }
    catch {
      throw new ApplicationConfigurationError({ environment, field: "configuration", source, reason: "input_invalid_json" });
    }
    validateConfigurationStructure(value, { environment, source }, kind);
    return value as unknown as Record<string, unknown>;
  }

  let merged: Record<string, unknown> = {};
  for (const [source, kind] of [[defaults, "defaults"], [profile, "layer"]] as const) {
    merged = merge(merged, (await input(source, kind))!, source, sources);
  }
  if (environment === "test") {
    const override = await input(local, "layer", true);
    if (override !== undefined) {
      validateLocal(override, environment, local);
      merged = merge(merged, override, local, sources);
    }
  }
  validateConfigurationStructure(merged, { environment, source: profile, sources }, "complete");
  const configuration = await resolveConfigurationDomains(merged, { environment, repositoryRoot: root, sources, profile, reader: inputReader });
  const { publishing: _publishing, ...hostConfiguration } = configuration;
  // Packaging still verifies signed candidates, even on a target that is not
  // served yet. Only the client projections opt out of production discovery.
  const host: HostApplicationConfiguration = environment === "production" && target?.updater !== productionFeedTarget
    ? { ...hostConfiguration, updater: { enabled: false, requestTimeoutSeconds: configuration.updater.requestTimeoutSeconds } }
    : environment === "test" && target
      ? { ...hostConfiguration, delivery: { ...hostConfiguration.delivery, cuaArchive: pathToFileURL(
          join(root, ".runtime/local-delivery/cua", target.nodeOS + "-" + target.nodeArch, "driver.archive"),
        ).href } }
      : hostConfiguration;
  const tauriConfiguration: TauriConfigurationOverlay = {
    // The updater archive must include managed Git and the final app signature.
    // Build it only after finalizing the bundle, never during Tauri build.
    bundle: { createUpdaterArtifacts: false },
    plugins: { updater: {
      pubkey: host.updater.publicKey ?? "",
      endpoints: host.updater.enabled ? [host.updater.endpoint!] : [],
      dangerousInsecureTransportProtocol: host.updater.enabled && environment === "test" &&
        new URL(host.updater.endpoint!).protocol === "http:",
    } },
  };
  const inputDigest = await digestBuildInputs({
    namespace: "application-configuration-v1",
    values: [["effective-configuration", canonical(configuration)], ["client", canonical(host)]],
  });
  return freeze({ configuration, hostConfiguration: host, tauriConfiguration, inputDigest, sources });
}

function isEnvironment(value: unknown): value is ApplicationEnvironment { return value === "test" || value === "production"; }
function record(value: unknown): value is Record<string, unknown> { return value !== null && typeof value === "object" && !Array.isArray(value); }

function merge(base: Record<string, unknown>, overlay: Record<string, unknown>, source: string, sources: Record<string, string>, prefix = ""): Record<string, unknown> {
  const result = { ...base };
  for (const [key, value] of Object.entries(overlay)) {
    const field = prefix ? `${prefix}.${key}` : key;
    sources[field] = source;
    result[key] = record(value) ? merge(record(base[key]) ? base[key] : {}, value, source, sources, field) :
      Array.isArray(value) ? structuredClone(value) : value;
  }
  return result;
}

function validateLocal(value: Record<string, unknown>, environment: ApplicationEnvironment, source: string, prefix = ""): void {
  for (const [key, member] of Object.entries(value)) {
    const field = prefix ? `${prefix}.${key}` : key;
    if (record(member)) validateLocal(member, environment, source, field);
    else if (!localFields.has(field)) {
      throw new ApplicationConfigurationError({ environment, field, source, reason: "local_override_forbidden" });
    }
  }
}

function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join(",")}]`;
  if (record(value)) return `{${Object.keys(value).sort().map(key => `${JSON.stringify(key)}:${canonical(value[key])}`).join(",")}}`;
  return JSON.stringify(value);
}

function freeze<T>(value: T): T {
  if (value !== null && typeof value === "object") {
    for (const member of Object.values(value)) freeze(member);
    Object.freeze(value);
  }
  return value;
}
