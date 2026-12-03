import type { SessionEvent, SessionMessagePart } from "../../../types/session";
import { historyWorkMetrics as work } from "./historyWorkMetrics";
import { hasFinalAnswerText } from "../../../lib/sessionPartText.ts";
import { displayArrayHasMatch, primeDisplayArray } from "./persistentDisplayArray";
type Node = { zero?: Node; one?: Node; positions?: ReadonlyMap<string, number> };
const indices = new WeakMap<SessionEvent[], DisplayPositionIndex>();
function hash(id: string) {
  let value = 5381;
  for (let i = 0; i < id.length; i++) value = (value * 33 ^ id.charCodeAt(i)) | 0;
  return value;
}
function put(node: Node, id: string, position: number, value: number, bit = 0): Node {
  work.indexVisits++;
  if (bit === 32) {
    work.slotsCopied += node.positions?.size ?? 0;
    const positions = new Map(node.positions); positions.set(id, position); return { positions };
  }
  work.slotsCopied += 2;
  return value & 1 << bit ? { ...node, one: put(node.one ?? {}, id, position, value, bit + 1) }
    : { ...node, zero: put(node.zero ?? {}, id, position, value, bit + 1) };
}
function remove(node: Node, id: string, value: number, bit = 0): Node {
  work.indexVisits++;
  if (bit === 32) {
    if (!node.positions?.has(id)) return node;
    work.slotsCopied += node.positions.size;
    const positions = new Map(node.positions); positions.delete(id);
    return { positions };
  }
  const branch = value & 1 << bit ? "one" : "zero";
  const child = node[branch];
  if (!child) return node;
  const next = remove(child, id, value, bit + 1);
  if (next === child) return node;
  work.slotsCopied += 2;
  return { ...node, [branch]: next };
}
export class DisplayPositionIndex {
  private recent: { id: string; position: number | undefined } | undefined;

  constructor(private readonly root: Node = {}) {}
  with(id: string, position: number): DisplayPositionIndex {
    return new DisplayPositionIndex(put(this.root, id, position, hash(id)));
  }
  without(id: string): DisplayPositionIndex {
    const root = remove(this.root, id, hash(id));
    return root === this.root ? this : new DisplayPositionIndex(root);
  }
  get(id: string): number | undefined {
    if (this.recent?.id === id) return this.recent.position;
    const value = hash(id);
    let node: Node | undefined = this.root;
    for (let bit = 0; node && bit < 32; bit++) {
      work.indexVisits++; node = value & 1 << bit ? node.one : node.zero;
    }
    work.indexVisits++;
    const position = node?.positions?.get(id);
    this.recent = { id, position };
    return position;
  }
  has(id: string): boolean { return this.get(id) !== undefined; }
}
export function primeChatEvents(events: SessionEvent[]) {
  if (indices.has(events)) return;
  let index = new DisplayPositionIndex();
  for (let i = 0; i < events.length; i++) {
    work.slotsRead++;
    const event = events[i]!;
    index = index.with(event.eventId, i);
    primeMessageParts(event.parts);
  }
  primeDisplayArray(events);
  indices.set(events, index);
}
export function chatEventPosition(events: SessionEvent[], id: string): number | undefined {
  primeChatEvents(events);
  return indices.get(events)!.get(id);
}
export function inheritChatEventsIndex(previous: SessionEvent[], next: SessionEvent[], eventId: string, position: number) {
  const node = indices.get(previous)!;
  indices.set(next, previous.length === next.length ? node : node.with(eventId, position));
}

const userBodies = new WeakMap<readonly SessionEvent[], ReadonlyMap<string, SessionEvent>>();
export function chatUserBodies(events: readonly SessionEvent[]): ReadonlyMap<string, SessionEvent> {
  let ids = userBodies.get(events);
  if (!ids) {
    ids = new Map(events.filter(event => event.kind === "userMessage").map(event => [event.eventId, event]));
    userBodies.set(events, ids);
  }
  return ids;
}

export function inheritChatUserBodies(previous: SessionEvent[], next: SessionEvent[]): void {
  userBodies.set(next, chatUserBodies(previous));
}

const partText = (part: SessionMessagePart) => part.kind === "text" ? part.text : "";
const partProviderTurn = (part: SessionMessagePart) => part.providerTurnId ?? null;
export function primeMessageParts(parts: SessionMessagePart[]) {
  primeDisplayArray(parts, partText, partProviderTurn, hasFinalAnswerText);
}

export function messageHasFinalAnswer(parts: SessionMessagePart[]): boolean {
  return displayArrayHasMatch(parts, hasFinalAnswerText);
}
