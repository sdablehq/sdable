import { reportError } from "../lib/errorReporting.ts";
import { createProjectStore, type ProjectStore } from "../state/project/projectStore";

export type ProjectGitSnapshot = {
  value: string[] | null;
  loading: boolean;
  error: unknown;
};
type Entry = {
  scope: ProjectStore;
  request: Promise<void> | null;
  dirty: boolean;
  listeners: Set<() => void>;
  dispose: (() => void) | null;
};

export class ProjectGitCollection {
  private paused = false;
  private readonly entries = new Map<string, Entry>();
  private readonly query: (projectId: string) => Promise<string[]>;
  constructor(query: (projectId: string) => Promise<string[]>,
    private readonly projectScope?: (projectId: string) => ProjectStore,
    private readonly observe?: (projectId: string, invalidate: () => void) => () => void) { this.query = query; }

  private entry(projectId: string): Entry {
    let entry = this.entries.get(projectId);
    const scope = this.projectScope?.(projectId);
    if (entry && scope && entry.scope !== scope) {
      this.entries.delete(projectId);
      entry = undefined;
    }
    if (!entry) {
      entry = { scope: scope ?? createProjectStore(projectId), request: null, dirty: false, listeners: new Set(), dispose: null };
      for (const [id, old] of this.entries) {
        if (this.entries.size < 8) break;
        if (!old.listeners.size && !old.request && old.scope.canRelease()) this.entries.delete(id);
      }
      this.entries.set(projectId, entry);
    }
    return entry;
  }

  snapshot(projectId: string): ProjectGitSnapshot { return this.entry(projectId).scope.store.getState().git; }

  subscribe(projectId: string, listener: () => void): () => void {
    const entry = this.entry(projectId);
    const release = entry.scope.retain();
    entry.listeners.add(listener);
    this.retainObservation(projectId, entry);
    return () => { entry.listeners.delete(listener); this.releaseObservation(entry); release(); };
  }

  private retainObservation(projectId: string, entry: Entry) {
    if (!entry.dispose && this.observe) entry.dispose = this.observe(projectId, () => this.invalidate(projectId));
  }

  private releaseObservation(entry: Entry) {
    if (entry.listeners.size || entry.request) return;
    entry.dispose?.();
    entry.dispose = null;
  }

  private publish(entry: Entry, snapshot: ProjectGitSnapshot) {
    entry.scope.store.setState({ git: snapshot });
    for (const listener of entry.listeners) listener();
  }

  refresh(projectId: string): Promise<void> {
    const entry = this.entry(projectId);
    if (this.paused) { entry.dirty = true; return Promise.resolve(); }
    if (entry.request) return entry.request;
    const release = entry.scope.holdRequest();
    entry.request = Promise.resolve().then(async () => {
      try {
        do {
          entry.dirty = false;
          this.publish(entry, { ...entry.scope.store.getState().git, loading: true });
          try {
            const value = await this.query(projectId);
            if (!entry.dirty) this.publish(entry, {
              value,
              loading: true,
              error: null,
            });
          } catch (error) {
            reportError(error);
            if (!entry.dirty) this.publish(entry, { ...entry.scope.store.getState().git, error });
          }
        } while (entry.dirty && entry.listeners.size && !this.paused);
      } finally {
        entry.request = null;
        this.publish(entry, { ...entry.scope.store.getState().git, loading: false });
        this.releaseObservation(entry);
        release();
      }
    });
    this.retainObservation(projectId, entry);
    return entry.request;
  }

  setPaused(paused: boolean): void {
    if (this.paused === paused) return;
    this.paused = paused;
    if (!paused) for (const [id, entry] of this.entries) {
      if (entry.dirty && entry.listeners.size) void this.refresh(id);
    }
  }

  invalidate(projectId: string): void {
    const entry = this.entry(projectId);
    entry.dirty = true;
    if (!this.paused && entry.listeners.size) void this.refresh(projectId);
  }
}

export function projectGitRefOptions(value: string[] | null, selectedRef: string): string[] {
  return [...new Set(["HEAD", ...(value ?? []), ...(selectedRef ? [selectedRef] : [])])];
}
