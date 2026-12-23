import type { MessageAdmissionResult, SessionMessageInput } from "../../apps/desktop/src/types/sessionMessage.ts";
import type { AgentMetadataCache, AgentSession, AgentTurn } from "../../apps/desktop/src/types/session.ts";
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

// A reload scheduled by the previous document can race an immediate selector
// match on that same document, losing the first click on the new page.
export async function reloadNativeDocument(endpoint: string, id: string) {
  await evaluate(endpoint, id,
    "window.__sdableReloadPending = true; setTimeout(() => location.reload(), 25); return true;");
  await playwrightExpect.poll(() => evaluate<boolean>(endpoint, id,
    "return !window.__sdableReloadPending && document.readyState === 'complete';"),
    { timeout: 30_000, intervals: [150], message: "Fresh native document" }).toBe(true);
}

export async function selectNativeCodexAccount(endpoint: string, id: string) {
  const call = <T>(command: string, args: Record<string, unknown> = {}) =>
    invoke<T>(endpoint, id, command, args, 120_000);
  const adapter = "codex";
  await call("select_node_runtime", { command: process.execPath });
  await call("use_system_agent_executable", { adapter });
  await call("check_agent_runtime", { adapter, optionId: "codex-cli" });
  await playwrightExpect.poll(async () => {
    const catalog = await call<AgentMetadataCache>("get_agent_catalog");
    return catalog.connectionLayers?.find(layer => layer.adapter === adapter)?.availability.options
      .find(option => option.id === "codex-cli")?.available;
  }, { timeout: 30_000, intervals: [250], message: "Installed Codex CLI" }).toBe(true);
  await call("set_agent_authentication_selection", { adapter, authenticationId: "account" });
  const account = await call<{ state: string }>("refresh_agent_account_authentication", { adapter });
  if (account.state !== "ready") throw new Error("The existing Codex account is not ready");
}


// Starting a session acknowledges admission. Completion and provider binding
// are separate published facts and must be observed for this specific turn.
export async function startNativeTurn(endpoint: string, id: string,
  input: Record<string, unknown> & { projectId: string; turnId: string }) {
  const { session } = await invoke<{ session: AgentSession }>(
    endpoint, id, "start_and_send_agent_message", input, 120_000);
  return readSettledNativeTurn(endpoint, id, session.id, input.projectId, input.turnId);
}

export async function enqueueNativeMessage(endpoint: string, id: string, sessionId: string, turnId: string,
  { model, reasoningEffort, serviceTier, content, images, outputLocale, permissionMode }: SessionMessageInput) {
  const admitted = await invoke<MessageAdmissionResult>(endpoint, id, "enqueue_session_message", {
    sessionId, turnId, input: { model, reasoningEffort, serviceTier, content, images, outputLocale, permissionMode },
  }, 120_000);
  if (admitted.outcome !== "queued") throw new Error("Expected an idle conversation to queue the message: " + admitted.outcome);
}

export async function readSettledNativeTurn(endpoint: string, id: string, sessionId: string, projectId: string, turnId: string) {
  let turn: AgentTurn | undefined;
  // A tool may hold the project store while preparing a temporary worktree.
  // Bound the read and all polls by the same settlement deadline.
  const timeout = 300_000;
  const deadline = performance.now() + timeout;
  await playwrightExpect.poll(async () => {
    const remaining = Math.max(1, Math.ceil(deadline - performance.now()));
    const turns = await invoke<AgentTurn[]>(endpoint, id, "list_agent_turns", { sessionId }, remaining);
    turn = turns.find(item => item.id === turnId);
    return turn?.phase;
  }, { timeout, intervals: [300, 500, 1000], message: "Native turn settlement" }).toBe("terminal");
  const sessions = await invoke<AgentSession[]>(endpoint, id, "list_agent_sessions",
    { projectId, sessionId });
  const bound = sessions.find(item => item.id === sessionId);
  if (!turn || !bound) throw new Error("The settled native session is missing");
  return { turn, session: bound };
}
