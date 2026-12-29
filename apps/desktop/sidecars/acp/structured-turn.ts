import type { Wire } from "./wire.ts";

// This bridge is owned by one disposable request. Never pass the schema to a
// connector's title generator, another thread or a follow-up turn.
export class StructuredTurn {
  private session?: string;
  private active = false;
  private claimed = false;
  private turn?: string;
  private readonly replies = new Map<string, string>();
  private claudeReply?: string;

  private readonly schema: Wire;

  constructor(schema: Wire) {
    this.schema = schema;
    if (schema?.type !== "object") throw new Error("Expected a JSON object schema");
  }

  prepareClaude(params: Wire): void {
    params._meta ??= {};
    const claude = params._meta.claudeCode ??= {};
    const options = claude.options ??= {};
    options.outputFormat = { type: "json_schema", schema: this.schema };
    if (!claude.emitRawSDKMessages?.some((filter: Wire) => filter.type === "result")) {
      claude.emitRawSDKMessages = [...(claude.emitRawSDKMessages ?? []), { type: "result" }];
    }
  }

  opened(id: string): void {
    if (!id || this.session) throw new Error("Structured ACP requires a fresh session");
    this.session = id;
  }

  begin(session: string): void {
    if (!this.session || session !== this.session || this.active) throw new Error("Unexpected structured ACP turn");
    this.active = true;
  }

  codexSchema(thread: string): Wire | undefined {
    if (!this.active || thread !== this.session) return;
    if (this.claimed) throw new Error("Structured Codex turn already started");
    this.claimed = true;
    return this.schema;
  }

  observeCodex({ message, request }: Wire): void {
    if (!this.claimed) return;
    if (request?.method === "turn/start" && request.params.threadId === this.session) {
      this.turn = message.result?.turn?.id;
    }
    const p = message.params;
    if (message.method === "item/completed" && p?.threadId === this.session && p.turnId &&
        p.item?.type === "agentMessage" && p.item.phase !== "commentary" && typeof p.item.text === "string") {
      this.replies.set(p.turnId, p.item.text);
    }
  }

  observeClaude({ sessionId, message }: Wire): void {
    if (!this.active || sessionId !== this.session || message?.type !== "result" ||
        message.subtype !== "success" || message.is_error || message.parent_tool_use_id) return;
    if (message.structured_output != null) this.claudeReply = JSON.stringify(message.structured_output);
  }

  finish(provider: string, result: Wire): void {
    if (result.stopReason !== "end_turn") return;
    const text = provider === "codex" ? this.turn && this.replies.get(this.turn) : this.claudeReply;
    if (!text) throw new Error("Provider omitted the structured answer");
    result._meta = { ...result._meta, "sdable.com/structured-output": { version: 1, text } };
  }
}
