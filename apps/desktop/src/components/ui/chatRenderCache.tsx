import {
  createContext,
  useContext,
  useLayoutEffect,
  type ReactNode,
} from "react";
import { registerHistoryPresentationRetention } from "../../state/project/historyRetention";
export type PreparedChatContent = {
  id: string;
  source: string;
  bucket: string;
};
type Entry = { value: unknown; size: number };
type Observation = () => string | null | undefined;
export class ChatRenderCache {
  private entries = new Map<string, Entry>();
  private bytes = 0;
  private identities = new WeakMap<object, Map<string, PreparedChatContent>>();
  private buckets = new Map<string, Set<PreparedChatContent>>();
  private contentKeys = new Map<string, PreparedChatContent>();
  private nextContent = 0;
  private observations = new Map<object, Observation>();
  private released = new Set<object>();
  private held: Observation[] = [];
  private surfaces = 0;
  private releaseTimer: ReturnType<typeof setTimeout> | undefined;
  constructor(
    private readonly budget = 4 * 1024 * 1024,
    private readonly limit = 128,
  ) {}
  private slot(kind: string, variant: string) {
    return kind + "\0" + variant;
  }
  getContent<T>(kind: string, identity: object, variant = ""): T | undefined {
    const key = this.identities.get(identity)?.get(this.slot(kind, variant));
    return key ? this.get<T>(key.id) : undefined;
  }
  prepareContent(
    kind: string,
    source: string,
    identity: object,
    variant = "",
  ): PreparedChatContent {
    const slot = this.slot(kind, variant),
      known = this.identities.get(identity)?.get(slot);
    if (known) return known;
    const bucket = slot + "\0" + source.length;
    let prepared: PreparedChatContent | undefined;
    for (const candidate of this.buckets.get(bucket) ?? []) {

      if (candidate.source === source) {
        prepared = candidate;
        break;
      }
    }

    prepared ??= { id: "content:" + this.nextContent++, source, bucket };
    let slots = this.identities.get(identity);
    if (!slots) {
      slots = new Map();
      this.identities.set(identity, slots);
    }
    slots.set(slot, prepared);
    return prepared;
  }
  setContent(key: PreparedChatContent, value: unknown, size: number): void {
    if (!this.store(key.id, value, size)) return;
    if (!this.contentKeys.has(key.id)) {
      let entries = this.buckets.get(key.bucket);
      if (!entries) {
        entries = new Set();
        this.buckets.set(key.bucket, entries);
      }
      entries.add(key);
      this.contentKeys.set(key.id, key);
    }
  }
  get<T>(key: string): T | undefined {
    const entry = this.entries.get(key);
    if (!entry) return undefined;
    this.entries.delete(key);
    this.entries.set(key, entry);
    return entry.value as T;
  }
  set(key: string, value: unknown, size: number): void {
    this.store(key, value, size);
  }
  private remove(key: string): void {
    const entry = this.entries.get(key);
    if (entry) {
      this.bytes -= entry.size;
      this.entries.delete(key);
    }
    const identity = this.contentKeys.get(key);
    if (identity) {
      const entries = this.buckets.get(identity.bucket);
      entries?.delete(identity);
      if (entries?.size === 0) this.buckets.delete(identity.bucket);
      this.contentKeys.delete(key);
    }
  }

  private pruneReleased() {
    for (const id of this.released) this.observations.delete(id);
    this.released.clear();
  }
  private requiredKeys(): Set<string> {
    const keys = new Set<string>();
    for (const lookup of [...this.observations.values(), ...this.held]) {
      const key = lookup();
      if (typeof key === "string") keys.add(key);
    }
    return keys;
  }
  private store(key: string, value: unknown, size: number): boolean {
    if (this.surfaces > 0) this.pruneReleased();
    const old = this.entries.get(key),
      pinned = this.requiredKeys();
    let bytes = this.bytes - (old?.size ?? 0) + size,
      count = this.entries.size + (old ? 0 : 1);
    const victims: string[] = [];
    for (const [candidate, entry] of this.entries) {
      if (bytes <= this.budget && count <= this.limit) break;
      if (candidate === key || pinned.has(candidate)) continue;
      victims.push(candidate);
      bytes -= entry.size;
      count--;
    }
    if (bytes > this.budget || count > this.limit) return false;
    for (const victim of victims) this.remove(victim);
    if (old) {
      this.bytes -= old.size;
      this.entries.delete(key);
    }
    this.entries.set(key, { value, size });
    this.bytes += size;
    return true;
  }
  openSurface(): () => void {
    if (this.surfaces++ === 0) this.held = [];
    return () => {
      if (--this.surfaces === 0) this.held = [...this.observations.values()];
    };
  }
  private observe(lookup: Observation): () => void {
    const id = {};
    this.observations.set(id, lookup);
    return () => {
      this.released.add(id);
      if (this.releaseTimer === undefined)
        this.releaseTimer = setTimeout(() => {
          this.releaseTimer = undefined;
          this.pruneReleased();
        }, 0);
    };
  }
  observeKey(key: string): () => void {
    return this.observe(() => key);
  }
  observeContent(
    kind: string,
    identity: object,
    variant = "",
    pending = false,
  ): () => void {
    return this.observe(() =>
      pending
        ? null
        : this.identities.get(identity)?.get(this.slot(kind, variant))?.id,
    );
  }
  retainedBytes(): number | null {
    const lookups =
      this.surfaces > 0 ? [...this.observations.values()] : this.held;
    const keys = new Set<string>();
    for (const lookup of lookups) {
      const key = lookup();
      if (typeof key !== "string" || !this.entries.has(key)) return null;
      keys.add(key);
    }
    if (this.surfaces === 0)
      for (const key of [...this.entries.keys()])
        if (!keys.has(key)) this.remove(key);
    return this.bytes + lookups.length * 64;
  }
}
const scopes = new WeakMap<object, ChatRenderCache>();
function cacheFor(scope: object): ChatRenderCache {
  let cache = scopes.get(scope);
  if (!cache) {
    cache = new ChatRenderCache();
    scopes.set(scope, cache);
    const owner = cache;
    registerHistoryPresentationRetention(scope, () => owner.retainedBytes());
  }
  return cache;
}
const CacheContext = createContext<ChatRenderCache | null>(null);
export function ChatRenderCacheProvider({
  scope,
  children,
}: {
  scope: object;
  children: ReactNode;
}) {
  const cache = cacheFor(scope);
  useLayoutEffect(() => cache.openSurface(), [cache]);
  return (
    <CacheContext.Provider value={cache}>{children}</CacheContext.Provider>
  );
}
export function useChatRenderCache(): ChatRenderCache | null {
  return useContext(CacheContext);
}
export function useChatRenderObservation(key: string | null): void {
  const cache = useChatRenderCache();
  useLayoutEffect(
    () => (key === null ? undefined : cache?.observeKey(key)),
    [cache, key],
  );
}
