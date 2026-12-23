import libraryEmpty from "../fixtures/library-empty.json";
import evidenceLong from "../fixtures/evidence-long.json";
import type { Project } from "../types/project";
import type { ChangeSummaryProjection } from "../types/projection";
import type { ChangeListQuery } from "../types/changeQuery";

interface IpcFixtureHandler {
  command: string;
  args?: unknown;
  value: unknown;
}

interface FixtureSet {
  schemaVersion: number;
  boundary: string;
  http: unknown[];
  ipc: IpcFixtureHandler[];
  initialChanges?: { projectId: string; items: ChangeSummaryProjection[] };
}

const fixtureSets: Record<string, FixtureSet> = {
  "library-empty": libraryEmpty as FixtureSet,
  "evidence-long": evidenceLong as FixtureSet,
};

function requestedFixtureSet(): FixtureSet | null {
  if (!import.meta.env.DEV && import.meta.env.VITE_SDABLE_TEST_AUTOMATION !== "1") return null;
  if (typeof window === "undefined") return null;
  const scenario = new URLSearchParams(window.location.search).get("scenario");
  return scenario ? fixtureSets[scenario] ?? null : null;
}

export function getScenarioInitialProject(): Project | null {
  const set = requestedFixtureSet();
  const projects = set?.ipc.find((handler) => handler.command === "list_projects")?.value;
  return Array.isArray(projects) && projects.length === 1 ? projects[0] as Project : null;
}

export function getScenarioInitialChangeId(projectId: string): string | null {
  const seed = requestedFixtureSet()?.initialChanges;
  return seed?.projectId === projectId && seed.items.length === 1 ? seed.items[0]!.change.id : null;
}

interface TauriInternals {
  invoke: (command: string, args?: unknown, options?: unknown) => Promise<unknown>;
  transformCallback: (callback: (...args: unknown[]) => void) => number;
  metadata: { currentWindow: { label: string } };
}

export function installScenarioStubIfRequested(): boolean {
  if (typeof window === "undefined") return false;
  const set = requestedFixtureSet();
  if (!set || set.boundary !== "tauriIpc") return false;
  const argsEqual = (a: unknown, b: unknown) => JSON.stringify(a ?? {}) === JSON.stringify(b ?? {});
  let callbackCounter = 0;
  const internals: TauriInternals = {
    invoke: async (command: string, args?: unknown) => {
      if (command === "query_changes") {
        const { projectId, query } = args as { projectId: string; query: ChangeListQuery };
        const seed = set.initialChanges;
        const scoped = seed?.projectId === projectId ? seed.items.filter((item) =>
          (!query.stage || item.change.stage === query.stage)
          && (!query.excludeStage || item.change.stage !== query.excludeStage)
          && (!query.activeOnly || !["Done", "Cancelled"].includes(item.change.stage))) : [];
        const matching = scoped.filter(({ change }) =>
          (!query.search || [change.title, "description" in change && typeof change.description === "string" ? change.description : ""].some(value => value.toLowerCase().includes(query.search!.trim().toLowerCase())))
          && (query.stageEnteredFromMs === undefined || (change.stageEnteredAtMs != null && change.stageEnteredAtMs >= query.stageEnteredFromMs))
          && (query.stageEnteredBeforeMs === undefined || (change.stageEnteredAtMs != null && change.stageEnteredAtMs < query.stageEnteredBeforeMs)));
        if (query.page !== undefined) matching.sort((a, b) => (b.change.createdAtMs ?? -1) - (a.change.createdAtMs ?? -1) || a.change.id.localeCompare(b.change.id));
        const page = query.page === undefined ? undefined : Math.min(query.page, Math.max(1, Math.ceil(matching.length / query.limit)));
        const offset = page === undefined ? 0 : (page - 1) * query.limit;
        return { items: matching.slice(offset, offset + query.limit), nextCursor: null, matchedCount: matching.length, totalCount: scoped.length, version: "fixture:1", page };
      }
      const handler = set.ipc.find((candidate) => candidate.command === command);
      if (handler && (!handler.args || argsEqual(handler.args, args))) return handler.value;
      if (command === "read_exploration") {
        const kind = (args as { query: { kind: string } }).query.kind;
        if (kind === "catalog") return {
          experiments: [], changes: [], conversations: [], experimentSpaces: [], changeSpaces: [], experimentChanges: [], references: [],
        };
        if (kind === "index") return { spaces: [], profiles: [], links: [] };
      }
      if (command === "read_empty_initiatives" || command === "read_ready_requirement_summaries") return [];
      if (command === "get_evidence_review") throw new Error("This scenario fixture has no persisted Review for the requested identity");
      return undefined;
    },
    transformCallback: (callback: (...args: unknown[]) => void) => {
      const id = ++callbackCounter;
      (window as unknown as Record<string, unknown>)[`_${id}`] = (...args: unknown[]) => callback(...args);
      return id;
    },
    metadata: { currentWindow: { label: "main" } },
  };
  (window as unknown as { __TAURI_INTERNALS__: TauriInternals }).__TAURI_INTERNALS__ = internals;
  return true;
}
