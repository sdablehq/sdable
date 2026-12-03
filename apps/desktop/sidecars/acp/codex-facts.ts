import { CodexReasoning } from "./codex-reasoning.ts";
import { FACTS, ITEM, updateId, type InputClaim } from "./input.ts";
import type { Wire, Send } from "./wire.ts";

type Scope = { turn: Wire; requestId?: string };
type ReviewObservation = { event: Wire; scope: Scope };
type Prompt = { requestId?: string; claim?: InputClaim; userItemId?: string };
type Item = { scope: Scope; completed: boolean; clientId?: string | null };
type ClaimBinding = { items: Map<string, InputClaim>; turns: Map<string, InputClaim>; requests: Map<string, InputClaim> };

export function isCodexReviewNotification(method: unknown): boolean {
  return method === "item/autoApprovalReview/started" || method === "item/autoApprovalReview/completed";
}
export class CodexFacts {
  private reasoning = new Map<string, Map<string, { projection: CodexReasoning; pending: Wire[]; replay?: Wire }>>();
  private reviews = new Map<string, Map<string, ReviewObservation[]>>();
  private turns = new Map<string, Map<string, Scope>>();
  private items = new Map<string, Map<string, Item>>();
  private prompts = new Map<string, Prompt>();
  private claims = new Map<string, ClaimBinding>();
  private output: Send;
  constructor(output: Send) { this.output = output; }
  begin(params: Wire, claim?: InputClaim): void {
    const requestId = params._meta?.[FACTS]?.requestId;
    const prompt: Prompt = { requestId };
    if (claim) prompt.claim = claim;
    this.prompts.set(params.sessionId, prompt);
    if (claim && requestId) this.binding(params.sessionId).requests.set(requestId, claim);
  }
  end(session: string): void {
    this.prompts.delete(session);
    this.reviews.delete(session);
  }
  forget(session: string): void {
    this.end(session);
    this.claims.delete(session);
    this.turns.delete(session);
    this.items.delete(session);
    this.reasoning.delete(session);
  }
  private binding(session: string): ClaimBinding {
    let binding = this.claims.get(session);
    if (!binding) { binding = { items: new Map(), turns: new Map(), requests: new Map() }; this.claims.set(session, binding); }
    return binding;
  }
  claimFor(session: string, update: Wire): InputClaim | undefined {
    const facts = update._meta?.[FACTS];
    if (!facts) return undefined;
    const binding = this.claims.get(session);
    if (!binding) return undefined;
    const itemId = facts.itemId;
    if (typeof itemId === "string" && itemId) {
      const direct = binding.items.get(itemId);
      if (direct) return direct;
      if (update.sessionUpdate === "user_message_chunk") {
        const item = this.items.get(session)?.get(itemId);
        if (!item || item.clientId != null) return undefined;
      }
    }
    const turnId = facts.turn?.id;
    if (typeof turnId === "string" && turnId) {
      const direct = binding.turns.get(turnId);
      if (direct) return direct;
    }
    const requestId = facts.requestId;
    return typeof requestId === "string" && requestId ? binding.requests.get(requestId) : undefined;
  }
  observe(packet: Wire): Wire[] {
    const relay: Wire[] = [];
    const { message, request } = packet;
    const p = message.params ?? {};
    const session = p.threadId ?? request?.params?.threadId ?? message.result?.thread?.id;
    if (!session) return relay;
    const register = (turn: Wire, live: boolean): Scope => {
      const turns = this.turns.get(session) ?? new Map<string, Scope>(); this.turns.set(session, turns);
      const scope = turns.get(turn.id) ?? { turn: { id: turn.id } };
      for (const timestamp of ["startedAt", "completedAt"]) {
        const msKey = `${timestamp}Ms`;
        const seconds = turn[timestamp];
        const milliseconds = typeof seconds === "number" ? turn[msKey] ?? seconds * 1_000 : turn[msKey];
        if (milliseconds !== undefined || seconds === null) scope.turn[msKey] = milliseconds ?? null;
      }
      if (turn.durationMs !== undefined) scope.turn.durationMs = turn.durationMs;
      const prompt = live ? this.prompts.get(session) : undefined;
      if (prompt) {
        if (prompt.requestId) scope.requestId = prompt.requestId;
        if (prompt.claim) this.binding(session).turns.set(turn.id, prompt.claim);
      }
      turns.set(turn.id, scope);
      const items = this.items.get(session) ?? new Map<string, Item>(); this.items.set(session, items);
      for (const item of turn.items ?? []) {
        items.set(item.id, { scope, completed: true, clientId: item.clientId ?? null });
        if (!live && item.type === "reasoning") this.reasoningItem(session, item.id).replay = item;
      }
      return scope;
    };
    for (const turn of message.result?.thread?.turns ?? []) register(turn, false);
    if (request?.method === "thread/turns/list") for (const turn of message.result?.data ?? []) register(turn, false);
    if (request?.method === "thread/items/list") {
      for (const entry of message.result?.data ?? []) register({ id: entry.turnId, items: [entry.item] }, false);
    }
    const turn = p.turn ?? message.result?.turn;
    if (turn) {
      const scope = register(turn, message.method === "turn/started" || request?.method === "turn/start" || message.method === "turn/completed");
      if (this.prompts.has(session)) this.output({ jsonrpc: "2.0", method: "session/update", params: { sessionId: session, update: this.decorate(session, { sessionUpdate: "session_info_update" }, scope) } });
    }
    if (isCodexReviewNotification(message.method) && typeof p.reviewId === "string" && p.reviewId
        && typeof p.turnId === "string" && p.turnId) {
      const scope = this.turns.get(session)?.get(p.turnId) ?? register({ id: p.turnId }, true);
      const reviews = this.reviews.get(session) ?? new Map<string, ReviewObservation[]>();
      this.reviews.set(session, reviews);
      const id = `guardian_assessment:${p.reviewId}`;
      const pending = reviews.get(id) ?? [];
      pending.push({ event: p, scope });
      reviews.set(id, pending);
    }
    if (message.method?.startsWith("item/reasoning/") && p.itemId && p.turnId) {
      const scope = this.turns.get(session)?.get(p.turnId) ?? register({ id: p.turnId }, true);
      this.items.get(session)!.set(p.itemId, { scope, completed: false });
      const state = this.reasoningItem(session, p.itemId);
      if (message.method === "item/reasoning/summaryPartAdded") state.projection.section("summary", p.summaryIndex);
      const channel = message.method === "item/reasoning/summaryTextDelta" ? "summary"
        : message.method === "item/reasoning/textDelta" ? "raw" : undefined;
      if (channel) for (const update of state.projection.delta(p.itemId, channel,
        channel === "summary" ? p.summaryIndex : p.contentIndex, p.delta)) this.enqueue(session, update, relay);
    }
    if (p.item && p.turnId) {
      const scope = this.turns.get(session)?.get(p.turnId) ?? register({ id: p.turnId }, true);
      const completed = message.method === "item/completed";
      const items = this.items.get(session)!;
      items.set(p.item.id, { scope, completed, clientId: p.item.clientId ?? null });
      const prompt = this.prompts.get(session);
      if (p.item.type === "userMessage" && p.item.clientId == null && prompt?.claim && !prompt.userItemId) {
        prompt.userItemId = p.item.id;
        this.binding(session).items.set(p.item.id, prompt.claim);
      }
      if (p.item.type === "reasoning") {
        const state = this.reasoningItem(session, p.item.id);
        if (completed) for (const update of state.projection.complete(p.item)) this.enqueue(session, update, relay);
      }
      if (completed && ["agentMessage", "reasoning"].includes(p.item.type)) {
        const status = { sessionUpdate: "sdable_item_status", messageId: p.item.id, _meta: { [ITEM]: "completed" } };
        if (p.item.type === "reasoning") this.enqueue(session, status, relay);
        else this.output({ jsonrpc: "2.0", method: "session/update", params: { sessionId: session, update: this.decorate(session, status, scope) } });
      }
    }
    return relay;
  }
  private reasoningItem(session: string, id: string): { projection: CodexReasoning; pending: Wire[]; replay?: Wire } {
    let items = this.reasoning.get(session);
    if (!items) { items = new Map(); this.reasoning.set(session, items); }
    let state = items.get(id);
    if (!state) { state = { projection: new CodexReasoning(), pending: [] }; items.set(id, state); }
    return state;
  }
  private enqueue(session: string, update: Wire, relay: Wire[]): void {
    this.reasoningItem(session, update.messageId).pending.push(this.decorate(session, update));
    relay.push({ itemId: update.messageId, delta: update.content?.text ?? "" });
  }
  private projectReview(session: string, update: Wire): Wire | undefined {
    if (update.sessionUpdate !== "tool_call" && update.sessionUpdate !== "tool_call_update") return;
    const reviews = this.reviews.get(session);
    const pending = reviews?.get(update.toolCallId);
    if (!reviews || !pending) return;
    const review = pending.shift();
    if (!pending.length) reviews.delete(update.toolCallId);
    if (!review) return;
    if (update.sessionUpdate === "tool_call") {
      return this.decorate(session, { ...update, rawInput: review.event }, review.scope);
    }
    const output: Wire = { ...update, rawOutput: review.event };
    delete output.rawInput;
    return this.decorate(session, output, review.scope);
  }
  project(session: string, update: Wire): Wire[] {
    const review = this.projectReview(session, update);
    if (review) return [review];
    const state = update.sessionUpdate === "agent_thought_chunk"
      ? this.reasoning.get(session)?.get(update.messageId) : undefined;
    if (!state) return [this.decorate(session, update)];
    const pending = state.pending.shift();
    if (pending) return [pending];
    if (!state.replay) return [];
    const item = state.replay;
    delete state.replay;
    return new CodexReasoning().complete(item).map(part => this.decorate(session, part));
  }
  decorate(session: string, update: Wire, known?: Scope): Wire {
    const item = this.items.get(session)?.get(updateId(update) ?? "");
    const scope = known ?? item?.scope;
    if (!scope) return update;
    const t = scope.turn;
    return { ...update, _meta: { ...update._meta,
      ...(item?.completed ? { [ITEM]: "completed" } : {}),
      [FACTS]: { version: 1, sessionId: session, turn: { id: t.id, startedAtMs: t.startedAtMs, completedAtMs: t.completedAtMs, durationMs: t.durationMs },
        ...(updateId(update) ? { itemId: updateId(update) } : {}),
        ...(scope.requestId ? { requestId: scope.requestId, binding: true } : {}),
      },
    } };
  }
}
