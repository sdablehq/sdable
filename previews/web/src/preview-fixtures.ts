import { createHash } from "node:crypto";

export const FIXTURE_SCHEMA_VERSION = 1;

export interface HttpFixture {
  url: string;
  method?: string;
  status: number;
  headers?: Record<string, string>;
  body: string;
}
export interface IpcFixture { command: string; args?: unknown; value: unknown }
export interface FixtureSet {
  schemaVersion: number;
  boundary: "httpFetch" | "tauriIpc";
  http: HttpFixture[];
  ipc: IpcFixture[];
  digest?: string;
}
export interface RecordedHttpResponse {
  url: string;
  method: string;
  status: number;
  headers: Record<string, string>;
  body: string;
}
type ValidationResult = { ok: true } | { ok: false; error: string };

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

export function digestFixtureSet(set: object): string {
  const canonical = { ...(set as Record<string, unknown>) };
  delete canonical.digest;
  const bytes = JSON.stringify(canonical);
  const hash = createHash("sha256").update(`fixture-set/v${FIXTURE_SCHEMA_VERSION}:${bytes}`).digest("hex");
  return `sha256:${hash}`;
}

export function validateFixtureSet(set: unknown): ValidationResult {
  if (!isRecord(set) || set.schemaVersion !== FIXTURE_SCHEMA_VERSION) {
    const schemaVersion = isRecord(set) ? set.schemaVersion : undefined;
    return { ok: false, error: `unsupported fixture schema version: ${schemaVersion}` };
  }
  if (set.boundary === "httpFetch") {
    if (!Array.isArray(set.http) || set.http.length === 0) {
      return { ok: false, error: "httpFetch fixture set requires at least one matcher" };
    }
    for (const matcher of set.http) {
      if (!isRecord(matcher)) throw new TypeError("http matcher must be an object");
      if (typeof matcher.url !== "string" || matcher.url.trim() === "") {
        return { ok: false, error: "http matcher url must not be empty" };
      }
      if (typeof matcher.status !== "number" || !Number.isInteger(matcher.status) || matcher.status < 200 || matcher.status > 599) {
        return { ok: false, error: "http matcher status must be between 200 and 599" };
      }
    }
    if (Array.isArray(set.ipc) && set.ipc.length > 0) {
      return { ok: false, error: "httpFetch fixture set must not carry ipc handlers" };
    }
  } else if (set.boundary === "tauriIpc") {
    if (!Array.isArray(set.ipc) || set.ipc.length === 0) {
      return { ok: false, error: "tauriIpc fixture set requires at least one command handler" };
    }
    if (Array.isArray(set.http) && set.http.length > 0) {
      return { ok: false, error: "tauriIpc fixture set must not carry http matchers" };
    }
    const commands = new Set();
    for (const handler of set.ipc) {
      if (!isRecord(handler)) throw new TypeError("ipc handler must be an object");
      if (typeof handler.command !== "string" || handler.command.trim() === "") {
        return { ok: false, error: "ipc handler command must not be empty" };
      }
      if (commands.has(handler.command)) {
        return { ok: false, error: `duplicate ipc handler: ${handler.command}` };
      }
      commands.add(handler.command);
    }
  } else {
    return { ok: false, error: `fixture set boundary must be httpFetch or tauriIpc: ${set.boundary}` };
  }
  return { ok: true };
}

export function matchUrlPattern(pattern: string, url: string): boolean {
  if (pattern === "**") return true;
  if (pattern.startsWith("**/")) {
    const suffix = pattern.slice(3);
    return url === suffix || url.endsWith(suffix);
  }
  if (pattern.endsWith("/**")) {
    const prefix = pattern.slice(0, -3);
    return url.startsWith(prefix);
  }
  return url === pattern;
}

export function matchHttpFixture(
  fixtures: { http: HttpFixture[] },
  url: string,
  method?: string,
): HttpFixture | null {
  const methodValue = method?.toUpperCase();
  for (const matcher of fixtures.http) {
    if (matcher.method && matcher.method.toUpperCase() !== methodValue) continue;
    if (matchUrlPattern(matcher.url, url)) return matcher;
  }
  return null;
}

export function buildIpcStubSource(ipc: IpcFixture[]): string {
  const handlers = JSON.stringify(ipc);
  return `(() => {
    const handlers = ${handlers};
    const commands = new Map(handlers.map((handler) => [handler.command, handler]));
    const argsEqual = (a, b) => JSON.stringify(a ?? {}) === JSON.stringify(b ?? {});
    window.__TAURI_INTERNALS__ = {
      invoke: async (command, args) => {
        const handler = commands.get(command);
        if (handler && (!handler.args || argsEqual(handler.args, args))) return handler.value;
        return undefined;
      },
      metadata: { currentWindow: { label: "main" } },
    };
  })();`;
}

export function buildFixtureSetFromResponses(responses: RecordedHttpResponse[]): FixtureSet {
  const seen = new Set<string>();
  const http: HttpFixture[] = [];
  for (const response of responses) {
    if (typeof response.url !== "string" || response.url.trim() === "") continue;
    if (typeof response.body !== "string") continue;
    const status = Number.isInteger(response.status) ? response.status : 200;
    if (status < 200 || status > 599) continue;
    const method = typeof response.method === "string" ? response.method.toUpperCase() : "GET";
    const key = `${method} ${response.url}`;
    if (seen.has(key)) continue;
    seen.add(key);
    http.push({
      url: response.url,
      method,
      status,
      headers: sanitizeHeaders(response.headers),
      body: response.body,
    });
  }
  return { schemaVersion: FIXTURE_SCHEMA_VERSION, boundary: "httpFetch", http, ipc: [] };
}

function sanitizeHeaders(headers: Record<string, string> | undefined): Record<string, string> {
  const result: Record<string, string> = {};
  for (const [name, value] of Object.entries(headers ?? {})) {
    if (name.toLowerCase() === "content-type") {
      const [mediaType = ""] = String(value).split(";");
      result[name] = mediaType.trim();
      return result;
    }
  }
  return result;
}
