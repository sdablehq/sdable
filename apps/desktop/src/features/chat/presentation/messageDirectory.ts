import type { SessionEvent } from "../../../types/session";
import { primeDisplayArray, updateDisplayArray, truncateDisplayArray } from "../../projects/history/persistentDisplayArray";
import { DisplayPositionIndex } from "../../projects/history/projectionIndex";
import { presentationWorkMetrics } from "./workMetrics";

type DisplayPositions = Pick<ReadonlyMap<string, number>, "get" | "has">;
export type MessageDirectory = { ids: string[]; positions: DisplayPositions; displayedBodyIds: ReadonlySet<string> };
type DirectoryChange = { previous: WeakRef<readonly string[]>; from: number; positions: DisplayPositions };
const changes = new WeakMap<readonly string[], DirectoryChange>();
export function directoryChange(previous: readonly string[], next: readonly string[]): DirectoryChange | null {
  const change = changes.get(next);
  return change?.previous.deref() === previous ? change : null;
}
function bodyIds(ids: string[], positions: DisplayPositionIndex): ReadonlySet<string> {
  return {
    size: ids.length,
    has: id => positions.has(id),
    keys: () => ids.values(), values: () => ids.values(),
    *entries() { for (const id of ids) yield [id, id] as [string, string]; return undefined; },
    [Symbol.iterator]: () => ids.values(),
    forEach(callback, thisArg) { for (const id of ids) callback.call(thisArg, id, id, this); },
  };
}
export class MessageDirectoryOwner {
  private invalidated = false;
  private changedFrom: number | null = null;
  private scoped = false;
  private structureVersion = 0;
  private renderRevision = 0;
  get messageRenderVersion(): number { return this.renderRevision; }
  begin(structureVersion: number): void {
    this.invalidated = false;
    this.changedFrom = null;
    this.scoped = false;
    this.structureVersion = structureVersion;
  }
  invalidate(): void { this.invalidated = true; }
  replaceFromPosition(position: number | null): void {
    this.scoped = true;
    if (position !== null) this.changedFrom = Math.min(this.changedFrom ?? position, position);
  }
  appendFromPosition(position: number): void { this.replaceFromPosition(position); }
  publish(events: readonly SessionEvent[], structureVersion: number): void {
    if (this.structureVersion !== structureVersion && (this.invalidated || !this.scoped)) this.renderRevision++;
    if (this.invalidated || this.changedFrom !== null) this.update(events, this.invalidated ? null : this.changedFrom);
  }
  private positions = new DisplayPositionIndex();
  private users = new DisplayPositionIndex();
  private userIds: string[] = [];
  current: MessageDirectory = { ids: [], positions: this.positions, displayedBodyIds: bodyIds([], this.users) };

  private update(events: readonly SessionEvent[], changedFrom: number | null): void {
    const previous = this.current;
    const from = changedFrom ?? 0;
    let ids = changedFrom === null ? [] : previous.ids;
    let userIds = changedFrom === null ? [] : this.userIds;
    let positions = changedFrom === null ? new DisplayPositionIndex() : this.positions;
    let users = changedFrom === null ? new DisplayPositionIndex() : this.users;
    let userFrom = userIds.length;
    for (let position = from; changedFrom !== null && position < previous.ids.length; position++) {
      presentationWorkMetrics.displayIdentityVisits++;
      const id = previous.ids[position]!;
      userFrom = Math.min(userFrom, users.get(id) ?? userFrom);
      positions = positions.without(id); users = users.without(id);
    }
    primeDisplayArray(ids); primeDisplayArray(userIds);
    if (ids.length > from) ids = truncateDisplayArray(ids, from);
    if (userIds.length > userFrom) userIds = truncateDisplayArray(userIds, userFrom);
    for (let position = from; position < events.length; position++) {
      presentationWorkMetrics.displayIdentityVisits++;
      const event = events[position]!;
      ids = updateDisplayArray(ids, position, event.eventId, position + 1);
      positions = positions.with(event.eventId, position);
      if (event.kind === "userMessage") {
        users = users.with(event.eventId, userIds.length);
        userIds = updateDisplayArray(userIds, userIds.length, event.eventId, userIds.length + 1);
      }
    }
    if (changedFrom !== null && ids !== previous.ids)
      changes.set(ids, { previous: new WeakRef(previous.ids), from, positions: previous.positions });
    const displayedBodyIds = users === this.users && userIds === this.userIds ? previous.displayedBodyIds : bodyIds(userIds, users);
    this.positions = positions; this.users = users; this.userIds = userIds;
    this.current = { ids, positions, displayedBodyIds };
  }
}
