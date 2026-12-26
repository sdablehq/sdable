import { isAbsolute, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { ApplicationConfigurationError } from "./application-configuration-errors.ts";
import { configurationFieldSource } from "./application-configuration-schema.ts";
import type {
  ApplicationConfiguration, ApplicationConfigurationInput, ApplicationEnvironment, ConfigurationInputReader,
} from "./application-configuration-types.ts";

export async function resolveConfigurationDomains(
  input: ApplicationConfigurationInput,
  context: {
    environment: ApplicationEnvironment;
    repositoryRoot: string;
    sources: Readonly<Record<string, string>>;
    profile: string;
    reader: ConfigurationInputReader;
    windows: boolean;
  },
): Promise<ApplicationConfiguration> {
  const { environment, repositoryRoot, sources, profile, reader } = context;
  function reject(field: string, reason: "structure_invalid" | "source_invalid" | "timeout_invalid" | "public_key_invalid" | "input_unreadable"): never {
    throw new ApplicationConfigurationError({ environment, field, source: configurationFieldSource(field, sources, profile), reason });
  }
  function source(value: string, field: string, kind: "component" | "network", directory = false): string {
    if (value !== value.trim()) reject(field, "source_invalid");
    let url: URL;
    try {
      if (environment === "test" && kind !== "network" && !/^[a-zA-Z][a-zA-Z\d+.-]*:/.test(value)) {
        url = pathToFileURL(resolve(repositoryRoot, value));
      } else url = new URL(value);
    } catch { return reject(field, "source_invalid"); }
    if (url.username || url.password || url.hash || (directory && url.search)) reject(field, "source_invalid");
    if (directory && !url.pathname.endsWith("/")) url.pathname += "/";
    if (environment === "production") {
      if (url.protocol !== "https:" || loopback(url.hostname)) reject(field, "source_invalid");
      return url.href;
    }
    if (url.protocol === "file:") {
      if (kind === "network" || url.hostname || url.search) reject(field, "source_invalid");
      try {
        const normalized = pathToFileURL(fileURLToPath(url)).href;
        return directory && !normalized.endsWith("/") ? `${normalized}/` : normalized;
      }
      catch { return reject(field, "source_invalid"); }
    }
    if (kind === "component" || !["http:", "https:"].includes(url.protocol) || !loopback(url.hostname)) reject(field, "source_invalid");
    return url.href;
  }
  function officialRegistry(value: string, field: string): string {
    if (value !== value.trim()) reject(field, "source_invalid");
    let url: URL;
    try { url = new URL(value); } catch { return reject(field, "source_invalid"); }
    if (url.username || url.password || url.search || url.hash || url.href !== "https://registry.npmjs.org/") {
      return reject(field, "source_invalid");
    }
    return url.href;
  }
  async function publicKey(file: string, field: string, kind: "component" | "updater"): Promise<string> {
    if (file !== file.trim() || /^[a-zA-Z][a-zA-Z\d+.-]*:/.test(file)) reject(field, "public_key_invalid");
    const path = isAbsolute(file) ? file : resolve(repositoryRoot, file);
    let text: string | undefined;
    try { text = await reader.readText(path); }
    catch { return reject(field, "input_unreadable"); }
    if (text === undefined) reject(field, "input_unreadable");
    const value = text.trim();
    const bytes = base64(value);
    if (!bytes) reject(field, "public_key_invalid");
    if (kind === "component") {
      if (bytes.length !== 32) reject(field, "public_key_invalid");
    } else {
      const lines = bytes.toString("utf8").trim().split(/\r?\n/);
      const packet = lines.length === 2 ? base64(lines[1]!) : undefined;
      if (!lines[0]?.startsWith("untrusted comment:") || !packet || packet.length !== 42 ||
          packet.subarray(0, 2).toString("ascii") !== "Ed") reject(field, "public_key_invalid");
    }
    return value;
  }
  if (input.delivery.connectTimeoutSeconds > input.delivery.requestTimeoutSeconds) reject("delivery.connectTimeoutSeconds", "timeout_invalid");
  const preview = input.delivery.preview;
  const previewPublishing = input.publishing.preview;
  if (preview === undefined && (environment === "test" || previewPublishing !== undefined)) {
    reject("delivery.preview", "structure_invalid");
  }
  if (preview !== undefined && previewPublishing === undefined) {
    reject("publishing.preview", "structure_invalid");
  }
  function catalog(id: "tilt" | "cua") {
    const url = source(input.delivery[id].catalogUrl, "delivery." + id + ".catalogUrl", "component");
    return { catalogUrl: context.windows && environment === "production"
      ? new URL("catalog-windows-x86_64.json", url).href : url };
  }
  const delivery = {
    tilt: catalog("tilt"),
    cua: catalog("cua"),
    speech: { catalogUrl: source(input.delivery.speech.catalogUrl, "delivery.speech.catalogUrl", "component") },
    kata: { catalogUrl: source(input.delivery.kata.catalogUrl, "delivery.kata.catalogUrl", "component") },
    ...(preview === undefined ? {} : { preview: { catalogUrl: source(preview.catalogUrl, "delivery.preview.catalogUrl", "component") } }),
    publicKey: await publicKey(input.delivery.publicKeyFile, "delivery.publicKeyFile", "component"),
    connectTimeoutSeconds: input.delivery.connectTimeoutSeconds,
    requestTimeoutSeconds: input.delivery.requestTimeoutSeconds,
  };
  const updater = {
    enabled: input.updater.enabled,
    requestTimeoutSeconds: input.updater.requestTimeoutSeconds,
    ...(input.updater.endpoint === undefined ? {} : { endpoint: source(input.updater.endpoint, "updater.endpoint", "network") }),
    ...(input.updater.publicKeyFile === undefined ? {} : { publicKey: await publicKey(input.updater.publicKeyFile, "updater.publicKeyFile", "updater") }),
  };
  const connectors = {
    catalogPackage: input.connectors.catalogPackage,
    catalogTag: input.connectors.catalogTag,
    checkIntervalSeconds: input.connectors.checkIntervalSeconds,
    npmRegistry: officialRegistry(input.connectors.npmRegistry, "connectors.npmRegistry"),
  };
  if (connectors.catalogTag !== (environment === "test" ? "test" : "stable")) {
    reject("connectors.catalogTag", "source_invalid");
  }
  const publishing = {
    cua: { artifactBaseUrl: source(input.publishing.cua.artifactBaseUrl, "publishing.cua.artifactBaseUrl", "component", true) },
    tilt: { artifactBaseUrl: source(input.publishing.tilt.artifactBaseUrl, "publishing.tilt.artifactBaseUrl", "component", true) },
    ...(previewPublishing === undefined ? {} : { preview: { artifactBaseUrl: source(previewPublishing.artifactBaseUrl, "publishing.preview.artifactBaseUrl", "component", true) } }),
    updater: { artifactBaseUrl: source(input.publishing.updater.artifactBaseUrl, "publishing.updater.artifactBaseUrl", "network", true) },
  };
  return { schemaVersion: 1, environment, delivery, updater, connectors, publishing };
}

function base64(value: string): Buffer | undefined {
  if (!/^(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?$/.test(value) || !value) return undefined;
  const bytes = Buffer.from(value, "base64");
  return bytes.toString("base64") === value ? bytes : undefined;
}

function loopback(hostname: string): boolean {
  const host = hostname.replace(/\.$/, "");
  return host === "localhost" || host.endsWith(".localhost") || host === "[::1]" ||
    /^127(?:\.\d{1,3}){3}$/.test(host) || /^\[::ffff:7f[0-9a-f]{2}:[0-9a-f]{1,4}\]$/.test(host);
}
