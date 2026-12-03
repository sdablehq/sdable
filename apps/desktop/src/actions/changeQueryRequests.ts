import { boardTimeRange, isRelativeBoardTime, type BoardTimeSelection } from "../features/projects/boardTimeRange";
import type { ChangeListQuery, ChangeQueryPage, ChangeCountProjection } from "../types/changeQuery";
import type { BoardCard } from "../types/projection";
import type { ProjectStore } from "../state/project/projectStore";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "./readAdmission";
import type { BoardSummarySignal, BoardWorkRoundPatch } from "./boardSummarySubscriptions";
import { observeSummaryRevision, primeSummaryRevision } from "./summaryRevisionSync";

export function changeQueryKey(query: ChangeListQuery): string {
  return JSON.stringify([query.stage ?? null, query.excludeStage ?? null, query.activeOnly ?? false,
    query.stageEnteredFromMs ?? null, query.stageEnteredBeforeMs ?? null, query.search ?? null,
    query.cursor ?? null, query.page ?? null, query.limit]);
}

function observesCounts(query: ChangeListQuery | undefined): boolean {
  return Boolean(query && query.stage !== "Done" && query.page === undefined);
}

function observesWorkRound(query: ChangeListQuery | undefined): boolean {
  return query?.stage === "Running" && query.page === undefined;
}

export const emptyChangeQuery = { page: null, loading: false, error: null };
export const BOARD_QUERY_IDLE_MS = 30 * 60 * 1000;
type Retention = { identity: string; query: ChangeListQuery; timeSelection?: BoardTimeSelection; stream?: boolean };
type QueryScope = {
  consumers: number; pending: number; dirty: boolean; observation: number; resourceError: unknown; metadataError: unknown; metadataDirty: number; metadataResult?: { sequence: number; value: ChangeCountProjection }; query?: ChangeListQuery; retention?: Retention; idleSince: number;
  timer?: ReturnType<typeof setTimeout> | undefined;
  listeners: Set<(sequence: number) => void>;
};
type CardUpdate = { summary?: BoardCard; workRound?: BoardWorkRoundPatch };
type QueryRequest = { observation: number; updates: Map<string, CardUpdate>; promise: Promise<ChangeQueryPage> };
type ProjectQueries = {
  owner: ProjectStore; scopes: Map<string, QueryScope>;
  resources: Map<string, { sequence: number }>; resourceRequest: Promise<void> | null; metadataRequest: Promise<void> | null;
  initialSummarySync?: Promise<void>; appliedRevision: number | null;
  summarySequence: number; summaryPending: Map<string, number>;
  summaryRequest: Promise<void> | null;
};

export class ChangeQueryRequests {
  private readonly pending = new Map<string, QueryRequest>();
  private readonly projects = new Map<string, ProjectQueries>();
  private stopSignals: (() => void) | undefined;
  private summaryStart: Promise<void> | undefined;
  private summaryGeneration = 0;
  private summaryVisibility: (() => void) | undefined;
  private stopAdmission: (() => void) | undefined;
  constructor(private readonly query: (project: string, query: ChangeListQuery) => Promise<ChangeQueryPage>,
    private readonly projectScope?: (projectId: string) => ProjectStore,
    private readonly subscribeSummaries?: (listener: (signal: BoardSummarySignal) => void) => Promise<() => void> | (() => void),
    private readonly idleMs = BOARD_QUERY_IDLE_MS,
    private readonly matches?: (projectId: string, changeIds: string[], queries: ChangeListQuery[]) => Promise<string[][]>,
    private readonly counts?: (projectId: string, queries: ChangeListQuery[]) => Promise<ChangeCountProjection[]>,
    private readonly summaries?: (projectId: string, changeIds: string[]) => Promise<BoardCard[]>,
    private readonly summaryRevisions?: (projectIds: string[]) => Promise<{ projectId: string; revision: number }[]>) {}

  private scope(project: ProjectStore, key: string): QueryScope {
    let entry = this.projects.get(project.projectId);
    if (!entry || entry.owner !== project) {
      entry = { owner: project, scopes: new Map(), resources: new Map(), resourceRequest: null, metadataRequest: null,
        appliedRevision: null, summarySequence: 0, summaryPending: new Map(), summaryRequest: null };
      this.projects.set(project.projectId, entry);
    }
    let scope = entry.scopes.get(key);
    if (!scope) {
      scope = { consumers: 0, pending: 0, dirty: false, observation: 0, resourceError: null, metadataError: null, metadataDirty: 0, idleSince: Date.now(), listeners: new Set() };
      entry.scopes.set(key, scope);
    }
    return scope;
  }

  retained(project: ProjectStore, identity: string) {
    const entry = this.projects.get(project.projectId);
    if (entry?.owner !== project) return null;
    const matches = [...entry.scopes].filter(([, scope]) => scope.retention?.identity === identity);
    for (const [key, scope] of matches) this.releasePage(project, key, scope);
    const pages = project.store.getState().queryPages;
    return [...entry.scopes].reverse().find(([key, scope]) => scope.retention?.identity === identity && pages[key]?.page)?.[0] ?? null;
  }

  retain(project: ProjectStore, key: string, retention?: Retention, listener?: (sequence: number) => void) {
    const scope = this.scope(project, key);
    if (retention) { scope.retention = retention; scope.query = retention.query; }
    if (scope.timer) clearTimeout(scope.timer);
    scope.timer = undefined;
    const releaseProject = project.retain();
    scope.consumers++;
    if (listener) { scope.listeners.add(listener); if (scope.dirty) listener(scope.observation); }
    if (!this.stopSignals && !this.summaryStart && this.subscribeSummaries) {
      const generation = this.summaryGeneration;
      const started = this.subscribeSummaries(signal => this.onSummary(signal));
      this.summaryStart = Promise.resolve(started)
        .then(stop => {
          if (generation !== this.summaryGeneration) { stop(); return; }
          this.stopSignals = stop;
          for (const id of this.projects.keys()) void this.primeSummarySync(id);
          if (typeof document !== "undefined") {
            this.summaryVisibility = () => {
              if (document.visibilityState === "visible") {
                for (const id of this.projects.keys()) void this.checkSummarySync(id).catch(() => undefined);
              }
            };
            document.addEventListener("visibilitychange", this.summaryVisibility);
          }
        })
        .catch(() => undefined);
    }
    if (this.stopSignals && scope.consumers === 1) {
      const entry = this.projects.get(project.projectId);
      if (entry?.scopes.size === 1) {
        if (entry.initialSummarySync) void this.checkSummarySync(project.projectId).catch(() => undefined);
        else void this.primeSummarySync(project.projectId);
      }
    }
    if (!this.stopAdmission) this.stopAdmission = subscribeReadAdmission(() => {
      if (ordinaryProjectionReadsPaused()) return;
      for (const id of this.projects.keys()) void this.reconcileResources(id).catch(() => undefined);
    });
    this.prune(project, key);
    if (scope.metadataDirty) queueMicrotask(() => { void this.reconcileResources(project.projectId).catch(() => undefined); });
    return () => {
      scope.consumers--;
      if (listener) scope.listeners.delete(listener);
      if (!scope.consumers) scope.idleSince = Date.now();
      releaseProject();
      this.releasePage(project, key, scope);
      const selected = [...(this.projects.get(project.projectId)?.scopes ?? [])].find(([, candidate]) =>
        candidate.consumers && candidate.retention?.query.stage === scope.retention?.query.stage);
      if (selected) this.prune(project, selected[0]);
    };
  }

  private prune(project: ProjectStore, currentKey: string) {
    const scopes = this.projects.get(project.projectId)?.scopes;
    const current = scopes?.get(currentKey);
    if (!scopes || !current?.retention) return;
    for (const [key, scope] of scopes) {
      if (key === currentKey || scope.consumers || !scope.retention) continue;
      if (scope.retention.query.page !== undefined || current.retention.query.page !== undefined) {
        if (current.consumers && scope.retention.identity === current.retention.identity) {
          delete scope.retention;
          this.releasePage(project, key, scope);
        }
        continue;
      }
      if (scope.pending) continue;
      const sameColumn = scope.retention.query.stage === current.retention.query.stage;
      const sameWindow = scope.retention.identity === current.retention.identity &&
        scope.retention.query.stageEnteredFromMs === current.retention.query.stageEnteredFromMs &&
        scope.retention.query.stageEnteredBeforeMs === current.retention.query.stageEnteredBeforeMs;
      const sameStream = sameWindow && scope.retention.stream === true && current.retention.stream === true;
      if (sameColumn && !sameStream && (!sameWindow || scope.retention.query.cursor)) this.remove(project, key, scope);
    }
  }

  private remove(project: ProjectStore, key: string, scope: QueryScope) {
    if (scope.timer) clearTimeout(scope.timer);
    this.projects.get(project.projectId)?.scopes.delete(key);
    project.store.setState(current => {
      if (!(key in current.queryPages)) return current;
      const queryPages = { ...current.queryPages }; delete queryPages[key];
      return { queryPages };
    });
    if (![...this.projects.values()].some(entry => entry.scopes.size)) {
      this.stopSummaries();
      this.stopAdmission?.(); this.stopAdmission = undefined;
      this.projects.clear();
    }
  }

  private releasePage(project: ProjectStore, key: string, scope: QueryScope) {
    if (this.projects.get(project.projectId)?.scopes.get(key) !== scope || scope.consumers || scope.pending) return;
    if (!scope.retention || Date.now() - scope.idleSince >= this.idleMs) { this.remove(project, key, scope); return; }
    if (!scope.timer) {
      scope.timer = setTimeout(() => { scope.timer = undefined; this.releasePage(project, key, scope); }, this.idleMs - (Date.now() - scope.idleSince));
    }
  }

  releaseProject(projectId: string) {
    const entry = this.projects.get(projectId);
    if (!entry) return;
    for (const [key, scope] of entry.scopes) { this.pending.delete(JSON.stringify([projectId, key])); this.remove(entry.owner, key, scope); }
    this.projects.delete(projectId);
    if (!this.projects.size) this.stopSummaries();
  }

  private stopSummaries() {
    this.summaryGeneration += 1;
    this.stopSignals?.(); this.stopSignals = undefined;
    this.summaryStart = undefined;
    if (this.summaryVisibility) document.removeEventListener("visibilitychange", this.summaryVisibility);
    this.summaryVisibility = undefined;
  }

  private primeSummarySync(projectId: string): Promise<void> | undefined {
    const entry = this.projects.get(projectId);
    if (!entry || ![...entry.scopes.values()].some(scope => scope.consumers)) return undefined;
    return entry.initialSummarySync ??= this.checkSummarySync(projectId, true).catch(() => undefined);
  }

  private async checkSummarySync(projectId: string, initial = false) {
    const entry = this.projects.get(projectId);
    if (!entry || !this.summaryRevisions || ![...entry.scopes.values()].some(scope => scope.consumers)) return;
    const basis = entry.appliedRevision;
    const [observed] = await this.summaryRevisions([projectId]);
    if (this.projects.get(projectId) !== entry || entry.appliedRevision !== basis || observed?.projectId !== projectId) return;
    const revision = observed.revision;
    if (initial) { entry.appliedRevision = primeSummaryRevision(entry.appliedRevision, revision); return; }
    if (entry.appliedRevision === revision) return;
    entry.appliedRevision = revision;
    this.invalidate(projectId, null, this.nextSummarySequence(entry));
  }

  private nextSummarySequence(entry: ProjectQueries) {
    entry.summarySequence += 1;
    return entry.summarySequence;
  }

  private onSummary(signal: BoardSummarySignal) {
    const entry = this.projects.get(signal.projectId);
    if (!entry) return;
    if (![...entry.scopes.values()].some(scope => scope.consumers || scope.listeners.size)) return;
    const observed = observeSummaryRevision(entry.appliedRevision, signal.revision);
    if (!observed) return;
    const gap = observed.gap;
    const sequence = this.nextSummarySequence(entry);
    entry.appliedRevision = observed.revision;
    if (!gap && !signal.unresolved && !signal.removed && !signal.membership && signal.changeId) {
      const update = signal.summary ? { summary: signal.summary } : signal.workRound ? { workRound: signal.workRound } : null;
      if (update) {
        this.applyCardUpdate(signal.projectId, entry, signal.changeId, update);
        return;
      }
    }
    this.advanceInFlight(entry, signal.projectId, sequence,
      gap || signal.unresolved ? null : signal.changeId);
    if (gap || signal.unresolved || !signal.changeId) {
      this.invalidate(signal.projectId, null, sequence);
      return;
    }
    if (signal.removed || signal.membership) {
      this.invalidate(signal.projectId, signal.changeId, sequence, {
        total: signal.total,
        previousStage: signal.previousStage,
      });
      return;
    }
    this.markSummary(signal.projectId, entry, signal.changeId, sequence);
  }

  private advanceInFlight(entry: ProjectQueries, projectId: string, sequence: number, changeId?: string | null) {
    for (const [key, scope] of entry.scopes) {
      if (scope.query?.page !== undefined || (!scope.consumers && !scope.listeners.size)) continue;
      const request = this.pending.get(JSON.stringify([projectId, key]));
      if (!request) continue;
      request.observation = Math.max(request.observation, sequence);
      if (changeId) request.updates.delete(changeId);
      else request.updates.clear();
    }
  }

  private applyCardUpdate(projectId: string, entry: ProjectQueries, changeId: string, update: CardUpdate) {
    if (update.summary) entry.summaryPending.delete(changeId);
    const values = new Map([[changeId, update]]);
    for (const [key, scope] of entry.scopes) {
      if (!scope.consumers || (update.workRound && !observesWorkRound(scope.query))) continue;
      const pending = this.pending.get(JSON.stringify([projectId, key]));
      if (!pending) continue;
      const previous = pending.updates.get(changeId);
      pending.updates.set(changeId, update.summary ? update : { ...previous, ...update });
    }
    entry.owner.store.setState(current => {
      let queryPages: typeof current.queryPages | undefined;
      for (const [key, state] of Object.entries(current.queryPages)) {
        const scope = entry.scopes.get(key);
        if (!scope?.consumers || !state.page
          || (update.workRound && !observesWorkRound(scope.query))) continue;
        const page = this.patchCards(state.page, values);
        if (page !== state.page) {
          queryPages ??= { ...current.queryPages };
          queryPages[key] = { ...state, page };
        }
      }
      return queryPages ? { queryPages } : current;
    });
  }

  private patchCards(page: ChangeQueryPage, updates: Map<string, CardUpdate>): ChangeQueryPage {
    if (!updates.size) return page;
    let changed = false;
    const items = page.items.map(item => {
      const update = updates.get(item.change.id);
      if (!update) return item;
      const { summary, workRound } = update;
      let next = summary && !(summary.change.revision < item.change.revision) ? summary : item;
      if (workRound) {
        const previous = next.workRound;
        const status = workRound.status;
        if (!previous || previous.playing !== status.playing || previous.working !== status.working || previous.awaitingHuman !== status.awaitingHuman) {
          next = { ...next, workRound: status };
        }
      }
      changed ||= next !== item;
      return next;
    });
    return changed ? { ...page, items } : page;
  }

  private markSummary(projectId: string, entry: ProjectQueries, changeId: string, sequence: number) {
    entry.summaryPending.set(changeId, sequence);
    queueMicrotask(() => { void this.reconcileSummaries(projectId).catch(() => undefined); });
  }

  isStale(project: ProjectStore, key: string) {
    const entry = this.projects.get(project.projectId);
    const scope = entry?.scopes.get(key);
    return !!scope && (scope.dirty || !!scope.metadataDirty || this.membershipPending(project, key));
  }

  private membershipPending(project: ProjectStore, key: string) {
    const entry = this.projects.get(project.projectId);
    const scope = entry?.scopes.get(key);
    if (!entry || !scope?.query || scope.query.page !== undefined) return false;
    const pages = project.store.getState().queryPages;
    return [...entry.resources.keys()].some(id => {
      const contains = (state: (typeof pages)[string] | undefined) => state?.page?.items.some(item => item.change.id === id);
      return contains(pages[key]) || ![...entry.scopes].some(([pageKey, candidate]) =>
        candidate.query && candidate.query.page === undefined && contains(pages[pageKey]));
    });
  }

  resourceError(project: ProjectStore, key: string) {
    const scope = this.projects.get(project.projectId)?.scopes.get(key);
    return scope?.resourceError ?? scope?.metadataError ?? null;
  }

  observed(project: ProjectStore, key: string) {
    return this.projects.get(project.projectId)?.scopes.get(key)?.observation ?? 0;
  }

  private notify(projectId: string, key: string, scope: QueryScope, sequence: number) {
    scope.dirty = true;
    scope.observation = Math.max(scope.observation, sequence);
    for (const listener of scope.listeners) listener(sequence);
    const request = this.pending.get(JSON.stringify([projectId, key]));
    if (request) request.observation = Math.max(request.observation, sequence);
  }

  invalidate(projectId: string, resourceId: string | null, sequence: number, options?: { total?: boolean; previousStage?: string | null }) {
    const entry = this.projects.get(projectId);
    if (!entry) return;
    const pages = entry.owner.store.getState().queryPages;
    if (this.counts) {
      if (resourceId === null || options === undefined || options.total) {
        for (const scope of entry.scopes.values()) {
          if (!observesCounts(scope.query)) continue;
          scope.metadataDirty = Math.max(scope.metadataDirty, sequence);
        }
      } else if (options?.previousStage) {
        for (const scope of entry.scopes.values()) {
          if (!observesCounts(scope.query)) continue;
          if (scope.query?.stage === options.previousStage || scope.query?.activeOnly) {
            scope.metadataDirty = Math.max(scope.metadataDirty, sequence);
          }
        }
      }
    }
    if (resourceId && this.matches && [...entry.scopes.values()].some(scope => scope.query && scope.query.page === undefined)) {
      const previous = entry.resources.get(resourceId);
      for (const [key, state] of Object.entries(pages)) {
        const old = state.page?.items.find(item => item.change.id === resourceId);
        if (!old) continue;
        const scope = entry.scopes.get(key);
        if (scope?.query?.page !== undefined) continue;
        if (scope) scope.dirty = true;
        const request = this.pending.get(JSON.stringify([projectId, key]));
        if (request) request.observation = Math.max(request.observation, sequence);
      }
      entry.resources.set(resourceId, { sequence: Math.max(sequence, previous?.sequence ?? 0) });
      entry.owner.store.setState(current => ({ queryPages: Object.fromEntries(Object.entries(current.queryPages).map(([key, state]) =>
        [key, entry.scopes.get(key)?.query?.page === undefined && state.page?.items.some(item => item.change.id === resourceId) ? { ...state, loading: true } : state])) }));
      queueMicrotask(() => { void this.reconcileResources(projectId).catch(() => undefined); });
      return;
    }
    queueMicrotask(() => { void this.reconcileMetadata(projectId).catch(() => undefined); });
    for (const [key, scope] of entry.scopes) {
      if (scope.query?.page !== undefined) continue;
      if (resourceId && !pages[key]?.page?.items.some(item => item.change.id === resourceId)) continue;
      this.notify(projectId, key, scope, sequence);
    }
  }

  async reconcileResources(projectId: string, key?: string, retryPending = false): Promise<void> {
    if (retryPending) {
      const entry = this.projects.get(projectId);
      await Promise.allSettled([entry?.resourceRequest, entry?.metadataRequest, entry?.summaryRequest].filter(Boolean));
    }
    const entry = this.projects.get(projectId);
    const results = await Promise.allSettled([
      this.reconcileMetadata(projectId),
      this.reconcileMembership(projectId),
      ...(entry?.summaryPending.size ? [this.reconcileSummaries(projectId)] : []),
    ]);
    if (key !== undefined) {
      const entry = this.projects.get(projectId);
      const error = entry && this.resourceError(entry.owner, key);
      if (error) throw error;
      return;
    }
    const failure = results.find(result => result.status === "rejected");
    if (failure?.status === "rejected") throw failure.reason;
  }

  private reconcileMetadata(projectId: string): Promise<void> {
    const entry = this.projects.get(projectId);
    if (!entry || !this.counts || ordinaryProjectionReadsPaused()) return Promise.resolve();
    if (entry.metadataRequest) return entry.metadataRequest;
    const request = Promise.resolve().then(async () => {
      while (this.projects.get(projectId) === entry && !ordinaryProjectionReadsPaused()) {
        const batch = [...entry.scopes].filter(([, scope]) => scope.consumers && scope.query && scope.metadataDirty).slice(0, 100);
        if (!batch.length) return;
        const sequences = batch.map(([, scope]) => scope.metadataDirty);
        const release = entry.owner.holdRequest();
        try {
          const values = await this.counts!(projectId, batch.map(([, scope]) => scope.query!));
          if (values.length !== batch.length) throw new Error("Change query metadata response incomplete");
          if (this.projects.get(projectId) !== entry) return;
          const changed = new Map<string, { scope: QueryScope; sequence: number }>();
          entry.owner.store.setState(current => {
            const queryPages = { ...current.queryPages };
            batch.forEach(([key, scope], index) => {
              if (entry.scopes.get(key) !== scope || !scope.consumers || scope.metadataDirty !== sequences[index]) return;
              scope.metadataResult = { sequence: sequences[index]!, value: values[index]! };
              const state = queryPages[key];
              if (state?.page) {
                const metadata = values[index]!;
                const countChanged = state.page.countsDeferred || state.page.matchedCount !== metadata.matchedCount || state.page.totalCount !== metadata.totalCount;
                if (!state.page.countsDeferred && state.page.matchedCount !== metadata.matchedCount) {
                  scope.dirty = true;
                  changed.set(key, { scope, sequence: sequences[index]! });
                }
                const error = state.error === scope.metadataError ? null : state.error;
                if (countChanged || error !== state.error) queryPages[key] = { ...state,
                  page: countChanged ? { ...state.page, ...metadata, countsDeferred: false } : state.page, error };
              }
              scope.metadataDirty = 0;
              scope.metadataError = null;
            });
            return { queryPages };
          });
          for (const [key, { scope, sequence }] of changed) this.notify(projectId, key, scope, sequence);
        } catch (error) {
          if (this.projects.get(projectId) !== entry) return;
          if (batch.every(([key, scope], index) => entry.scopes.get(key) !== scope || !scope.consumers || scope.metadataDirty !== sequences[index])) continue;
          if (this.projects.get(projectId) === entry) entry.owner.store.setState(current => {
            const queryPages = { ...current.queryPages };
            batch.forEach(([key, scope], index) => {
              if (entry.scopes.get(key) !== scope || !scope.consumers || scope.metadataDirty !== sequences[index]) return;
              scope.metadataError = error;
              const state = queryPages[key];
              if (state) queryPages[key] = { ...state, error };
            });
            return { queryPages };
          });
          throw error;
        } finally { release(); }
      }
    }).finally(() => { if (entry.metadataRequest === request) entry.metadataRequest = null; });
    entry.metadataRequest = request;
    return request;
  }

  private reconcileMembership(projectId: string): Promise<void> {
    const entry = this.projects.get(projectId);
    if (!entry || !this.matches || !entry.resources.size || ordinaryProjectionReadsPaused()) return Promise.resolve();
    if (entry.resourceRequest) return entry.resourceRequest;
    const request = Promise.resolve().then(async () => {
      while (entry.resources.size && !ordinaryProjectionReadsPaused() && this.projects.get(projectId) === entry) {
        if (![...entry.scopes.values()].some(scope => scope.consumers)) return;
        const batch = [...entry.resources].slice(0, 100);
        const release = entry.owner.holdRequest();
        try {
          const scopes = [...entry.scopes].filter(([, scope]) => scope.consumers > 0 && scope.query && scope.query.page === undefined);
          const impacts = new Map<string, Set<string>>();
          for (let start = 0; start < scopes.length; start += 50) {
            const windows = scopes.slice(start, start + 50).map(([key, scope]) => {
              const queries = [scope.query!];
              const time = scope.retention?.timeSelection;
              if (time && (isRelativeBoardTime(time.start) || isRelativeBoardTime(time.end))) {
                const current = { ...scope.query!, ...boardTimeRange(time) };
                if (changeQueryKey(current) !== changeQueryKey(scope.query!)) queries.push(current);
              }
              return { key, scope, queries };
            });
            const result = await this.matches!(projectId, batch.map(([id]) => id), windows.flatMap(window => window.queries));
            if (result.length !== windows.reduce((count, window) => count + window.queries.length, 0)) throw new Error("Change membership response incomplete");
            if (this.projects.get(projectId) !== entry) return;
            let index = 0;
            for (const window of windows) {
              const ids = result.slice(index, index + window.queries.length).flat();
              index += window.queries.length;
              if (entry.scopes.get(window.key) === window.scope) impacts.set(window.key, new Set(ids));
            }
          }
          const pages = entry.owner.store.getState().queryPages;
          const affected = new Map<string, number>();
          for (const [id, pending] of batch) {
            const sequence = pending.sequence;
            if (entry.resources.get(id)?.sequence !== sequence) continue;
            for (const [key] of scopes) {
              if (impacts.get(key)?.has(id) || pages[key]?.page?.items.some(item => item.change.id === id)) affected.set(key, Math.max(sequence, affected.get(key) ?? 0));
            }
            entry.resources.delete(id);
          }
          for (const key of affected.keys()) {
            const scope = entry.scopes.get(key);
            if (scope) {
              scope.dirty = true;
              if (this.counts && observesCounts(scope.query)) {
                scope.metadataDirty = Math.max(scope.metadataDirty, affected.get(key)!);
              }
            }
          }
          if (affected.size) queueMicrotask(() => { void this.reconcileMetadata(projectId).catch(() => undefined); });
          entry.owner.store.setState(current => ({ queryPages: Object.fromEntries(Object.entries(current.queryPages).map(([key, state]) =>
            [key, affected.has(key) || entry.scopes.get(key)?.resourceError === state.error && state.error !== null
              ? { ...state, loading: false, error: entry.scopes.get(key)?.metadataError ?? null } : state])) }));
          for (const scope of entry.scopes.values()) scope.resourceError = null;
          for (const [key, sequence] of affected) {
            const scope = entry.scopes.get(key);
            if (scope) this.notify(projectId, key, scope, sequence);
          }
        } catch (error) {
          if (this.projects.get(projectId) === entry) {
            const ids = new Set(batch.map(([id]) => id));
            const pages = entry.owner.store.getState().queryPages;
            const known = [...entry.scopes].some(([key, scope]) => scope.query && scope.query.page === undefined &&
              pages[key]?.page?.items.some(item => ids.has(item.change.id)));
            entry.owner.store.setState(current => ({ queryPages: Object.fromEntries(Object.entries(current.queryPages).map(([key, state]) => {
              const belongs = state.page?.items.some(item => ids.has(item.change.id));
              const scope = entry.scopes.get(key);
              const affected = scope?.query?.page === undefined && (belongs || !known && scope?.query);
              if (affected && scope) scope.resourceError = error;
              return [key, affected ? { ...state, loading: false, error } : state];
            })) }));
          }
          throw error;
        } finally { release(); }
      }
    }).finally(() => { if (entry.resourceRequest === request) entry.resourceRequest = null; });
    entry.resourceRequest = request;
    return request;
  }

  private reconcileSummaries(projectId: string): Promise<void> {
    const entry = this.projects.get(projectId);
    const summaries = this.summaries;
    if (!entry || !summaries || !entry.summaryPending.size) return Promise.resolve();
    if (entry.summaryRequest) return entry.summaryRequest;
    const request = Promise.resolve().then(async () => {
      try {
        while (entry.summaryPending.size && this.projects.get(projectId) === entry && !ordinaryProjectionReadsPaused()) {
          const pages = entry.owner.store.getState().queryPages;
          const visible = new Set<string>();
          for (const [key, scope] of entry.scopes) {
            if (!scope.consumers) continue;
            for (const item of pages[key]?.page?.items ?? []) {
              if (entry.summaryPending.has(item.change.id)) visible.add(item.change.id);
            }
          }
          if (!visible.size) { entry.summaryPending.clear(); return; }
          const batch = [...entry.summaryPending].filter(([id]) => visible.has(id)).slice(0, 100);
          const sequences = new Map(batch);
          const release = entry.owner.holdRequest();
          try {
            const values = await summaries(projectId, batch.map(([id]) => id));
            if (this.projects.get(projectId) !== entry) return;
            const found = new Map(values.map(value => [value.change.id, value]));
            let missing = false;
            entry.owner.store.setState(current => {
              const queryPages = { ...current.queryPages };
              for (const [key, state] of Object.entries(queryPages)) {
                if (!entry.scopes.get(key)?.consumers || !state.page) continue;
                let changed = false;
                const items = state.page.items.map(item => {
                  if (entry.summaryPending.get(item.change.id) !== sequences.get(item.change.id)) return item;
                  const next = found.get(item.change.id);
                  if (!next) return item;
                  changed = true;
                  return next;
                });
                if (changed) queryPages[key] = { ...state, page: { ...state.page, items }, error: null };
              }
              return { queryPages };
            });
            for (const [id, pending] of batch) {
              if (entry.summaryPending.get(id) !== pending) continue;
              entry.summaryPending.delete(id);
              if (!found.has(id)) { missing = true; this.invalidate(projectId, id, this.nextSummarySequence(entry), { total: true }); }
            }
            if (!missing) return;
          } catch (error) {
            entry.owner.store.setState(current => ({ queryPages: Object.fromEntries(Object.entries(current.queryPages).map(([key, state]) => {
              if (!entry.scopes.get(key)?.consumers || !state.page) return [key, state];
              const belongs = state.page.items.some(item => entry.summaryPending.has(item.change.id));
              return [key, belongs ? { ...state, error } : state];
            }))}));
            throw error;
          } finally { release(); }
        }
      } finally {
        if (entry.summaryRequest === request) entry.summaryRequest = null;
      }
    });
    entry.summaryRequest = request;
    return request;
  }

  requestCounts(project: string, key: string): void {
    const entry = this.projects.get(project);
    const scope = entry?.scopes.get(key);
    if (!entry || !scope?.consumers || !scope.query?.stage || !observesCounts(scope.query)
      || scope.metadataDirty || !this.counts) return;
    scope.metadataDirty = ++entry.summarySequence;
    void this.reconcileResources(project).catch(() => undefined);
  }

  read(project: string, query: ChangeListQuery, observation: number): Promise<ChangeQueryPage> {
    const queryKey = changeQueryKey(query);
    const key = JSON.stringify([project, queryKey]);
    const existing = this.pending.get(key);
    if (existing) { existing.observation = Math.max(existing.observation, observation); return existing.promise; }
    const owner = this.projectScope?.(project);
    const scope = owner ? this.scope(owner, queryKey) : null;
    if (scope) scope.query = query;
    const release = owner?.holdRequest();
    if (scope) scope.pending++;
    const publish = (patch: Partial<{ page: ChangeQueryPage | null; loading: boolean; error: unknown }>) => {
      if (!owner || this.projects.get(project)?.scopes.get(queryKey) !== scope) return;
      owner.store.setState(current => ({ queryPages: { ...current.queryPages,
        [queryKey]: { ...(current.queryPages[queryKey] ?? emptyChangeQuery), ...patch } } }));
    };
    const canReconcile = () => (!scope || (scope.retention ? scope.listeners.size > 0 : scope.consumers > 0) &&
      this.projects.get(project)?.scopes.get(queryKey) === scope && (!owner || !this.membershipPending(owner, queryKey))) && !ordinaryProjectionReadsPaused();
    const request: QueryRequest = { observation, updates: new Map(), promise: Promise.resolve().then(async () => {
      try {
        if (this.summaryStart && !this.stopSignals) await this.summaryStart;
        if (this.stopSignals && scope?.consumers) await this.primeSummarySync(project);
        while (true) {
          const requested = request.observation;
          try {
            const page = this.patchCards(await this.query(project, query), request.updates);
            const metadata = scope?.metadataResult;
            if (!page.countsDeferred && metadata && metadata.sequence > requested && page.matchedCount !== metadata.value.matchedCount) request.observation = Math.max(request.observation, metadata.sequence);
            if (requested !== request.observation) { if (canReconcile()) continue; return page; }
            if (scope) scope.dirty = false;
            const reconciled = metadata && metadata.sequence > requested ? { ...page, ...metadata.value, countsDeferred: false } : page;
            publish({ page: reconciled, loading: false, error: scope?.metadataError ?? null });
            return reconciled;
          } catch (error) {
            if (requested !== request.observation && canReconcile()) continue;
            publish({ error }); throw error;
          }
        }
      } finally {
        if (this.pending.get(key) === request) this.pending.delete(key);
        publish({ loading: false });
        if (scope && owner) { scope.pending--; this.releasePage(owner, queryKey, scope); if (scope.retention) this.prune(owner, queryKey); }
        release?.();
      }
    }) };
    this.pending.set(key, request);
    publish({ loading: true, error: null });
    return request.promise;
  }
}
