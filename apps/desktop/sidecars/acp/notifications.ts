import { randomUUID } from "node:crypto";
import { supplementText, turnSupplement } from "./input.ts";
import type { Send, Wire } from "./wire.ts";

const META = "sdable.com/notifications";
const PREFIX = "sdable-notice:";
const TIMEOUT_MS = 1500;
type Window = { token: string; pending?: { id: string; finish: (result?: Wire) => void } };

// Only the live prompt owns this channel. Never pass the Host token to the connector.
export class NotificationHooks {
  private windows = new Map<string, Window>();
  private send: Send;
  constructor(send: Send) { this.send = send; }

  begin(session: string, meta: Wire | undefined): () => void {
    const value = meta?.[META];
    if (meta) delete meta[META];
    this.end(session);
    if (value?.version !== 1 || typeof value.token !== "string" || !value.token) return () => {};
    const window = { token: value.token };
    this.windows.set(session, window);
    return () => { if (this.windows.get(session) === window) this.end(session); };
  }

  end(session: string): void {
    this.windows.get(session)?.pending?.finish();
    this.windows.delete(session);
  }

  resolve(message: Wire): boolean {
    if (typeof message.id !== "string" || !message.id.startsWith(PREFIX)) return false;
    for (const window of this.windows.values()) {
      if (window.pending?.id === message.id) window.pending?.finish(message.result);
    }
    return true;
  }

  async output(input: Wire): Promise<Wire> {
    if (input.hook_event_name !== "PostToolUse" || input.agent_id) return {};
    const sessionId = input.session_id;
    const window = this.windows.get(sessionId);
    if (!window || window.pending) return {};
    const id = PREFIX + randomUUID();
    const result = await new Promise<Wire | undefined>(resolve => {
      const finish = (value?: Wire) => {
        clearTimeout(timer);
        delete window.pending;
        resolve(value);
      };
      const expiresAt = Date.now() + TIMEOUT_MS;
      const timer = setTimeout(finish, TIMEOUT_MS);
      window.pending = { id, finish };
      this.send({ jsonrpc: "2.0", method: "_sdable/notifications", id, params: { sessionId, token: window.token, expiresAt } });
    });
    const notice = turnSupplement(result && { ...result, version: 1 });
    if (!notice || this.windows.get(sessionId) !== window) return {};
    return { hookSpecificOutput: { hookEventName: "PostToolUse", additionalContext: supplementText(notice) } };
  }
}

export async function trustNotificationHook(peer: { request(method: string, params: Wire): Promise<Wire> }, cwd: string, hooks: Wire[], command: string): Promise<void> {
  const owned = hooks.filter(h => (h.command ?? h.hook?.command) === command);
  if (owned.length !== 1 || owned[0]?.enabled === false || owned[0]?.trustStatus === "trusted") return;
  const { key, currentHash } = owned[0]!;
  if (!key || !currentHash) return;
  try {
    await peer.request("_codex/hooks/trust", { cwd, hooks: [{ key, currentHash }] });
  } catch { /* Optional. Pending facts remain available at the next natural prompt. */ }
}
