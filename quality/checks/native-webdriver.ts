import { expect as playwrightExpect } from "@playwright/test";
import { failureProperty, isRecord } from "../contracts/value.ts";
import type { PreparationSnapshot } from "../../apps/desktop/src/types/storage.ts";

export function safeText(value: unknown) {
  const homedir = process.env.HOME;
  return (homedir ? String(value).replaceAll(homedir, "<home>") : String(value))
    .replace(/\b(Bearer|Basic)\s+[A-Za-z0-9._~+/=-]+/gi, "$1 <redacted>")
    .replace(/\b(token|api[_-]?key|password|secret|authorization)\s*[:=]\s*[^\s,&;]+/gi, "$1=<redacted>")
    .slice(0, 4000);
}
export function safeError(value: unknown) {
  if (!isRecord(value)) return { message: safeText(value) };
  const data = isRecord(value.data) ? value.data : {};
  return {
    ...(typeof value.code === "number" ? { code: value.code } : {}),
    ...(typeof value.error === "string" ? { error: safeText(value.error) } : {}),
    message: safeText(value.message ?? value),
    ...(typeof data.technicalDetail === "string" ? { technicalDetail: safeText(data.technicalDetail) } : {}),
    ...(typeof data.incidentId === "string" ? { incidentId: safeText(data.incidentId) } : {}),
  };
}
export async function webdriver<T = unknown>(endpoint: string, path: string, body?: unknown, timeout = 30_000): Promise<T> {
  const response = await fetch(endpoint + path, {
    method: body ? "POST" : "GET",
    ...(body ? { headers: { "content-type": "application/json" }, body: JSON.stringify(body) } : {}),
    signal: AbortSignal.timeout(timeout),
  });
  const json: unknown = await response.json();
  const value = failureProperty(json, "value");
  if (!response.ok) {
    throw new Error("WebDriver " + response.status + ": " + JSON.stringify(safeError(value ?? json)));
  }
  return value as T;
}
export async function session(endpoint: string) {
  const id = (await webdriver<{ sessionId: string }>(endpoint, "/session", { capabilities: { alwaysMatch: {} } })).sessionId;
  await webdriver(endpoint, "/session/" + id + "/timeouts", { script: 20 * 60_000 });
  return id;
}
export async function evaluate<T = unknown>(endpoint: string, id: string, script: string, args: unknown[] = [], timeout = 30_000): Promise<T> {
  const result = await webdriver(endpoint, "/session/" + id + "/execute/async", {
    script: "const done = arguments[arguments.length - 1]; (async () => { " + script + " })().then(done, error => done({ __sdableError: error && typeof error === 'object' ? { code: error.code, error: error.error, message: error.message, data: { technicalDetail: error.data?.technicalDetail, incidentId: error.data?.incidentId } } : { message: String(error) } }));",
    args,
  }, timeout);
  if (isRecord(result) && result.__sdableError) throw new Error("WebView invocation: " + JSON.stringify(safeError(result.__sdableError)));
  return result as T;
}
export async function invoke<T = unknown>(endpoint: string, id: string, command: string, args: Record<string, unknown> = {}, timeout = 30_000): Promise<T> {
  try {
    const result = await evaluate(endpoint, id,
      "return await window.__TAURI_INTERNALS__.invoke(arguments[0], arguments[1]);",
      [command, args], timeout);
    if (isRecord(result) && typeof result.code === "number") {
      if (result.code !== 0) throw new Error(JSON.stringify(safeError(result)));
      return result.data as T;
    }
    return result as T;
  } catch (error) {
    throw new Error(command + ": " + safeText(failureProperty(error, "message") ?? error), { cause: error });
  }
}

export async function waitPreparation(endpoint: string, id: string, command = "get_startup_preparation", args: Record<string, unknown> = {}, timeout = 120_000) {
  let ready!: PreparationSnapshot;
  await playwrightExpect.poll(async () => {
    const snapshot = await invoke<PreparationSnapshot | null>(endpoint, id, command, args);
    if (snapshot?.status === "blocked") throw new Error(command + " blocked: " + JSON.stringify(safeError(snapshot.error)));
    if (snapshot?.status !== "ready") return false;
    ready = snapshot;
    return true;
  }, { timeout, intervals: [150], message: command + " did not settle within " + timeout + " ms" }).toBe(true);
  return ready;
}
