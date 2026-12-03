import type { ChangeListQuery, ChangeQueryPage } from "@desktop/types/changeQuery";
import type { Change } from "@desktop/types/change";
import type { BoardCard } from "@desktop/types/projection";
import { changeFixture } from "../../../../fixtures/data/domain-data.ts";
import { isRecord } from "../../../../contracts/value.ts";
import type {} from "../../../board-query-browser-types.ts";

import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";

let revision = 1;
const boardRevisions = new Map<string, number>();
const datasetTime = Date.now();
window.queryNewChanges = [];
window.queryLog = [];
window.countLog = [];
window.unexpectedBoardCommands = [];
window.queryFailures = false;
window.queryExpire = false;
window.queryNotify = async (domain = "change", projectId = "p", resourceId = null) => {
  revision++;
  await emit("sdable-projection-invalidated", { revision, domain, projectId, resourceId });
  if (domain === "change") {
    const boardRevision = (boardRevisions.get(projectId) ?? 1) + 1;
    boardRevisions.set(projectId, boardRevision);
    await emit("sdable-change-summaries-changed", {
      projectId, revision: boardRevision, changeId: resourceId, membership: true, metadata: true, total: true,
    });
  }
};
function summary(record: Change & { hasDescription?: boolean }): BoardCard {
  const { id, projectId, title, stage, revision, createdAtMs, stageEnteredAtMs, hasDescription, description } = record;
  return { change: { id, projectId, title, stage, revision, createdAtMs, stageEnteredAtMs,
    hasDescription: hasDescription ?? Boolean(description) } };
}

function matchesTime(change: { stageEnteredAtMs: number }, query: ChangeListQuery) {
  return (query.stageEnteredFromMs === undefined || change.stageEnteredAtMs >= query.stageEnteredFromMs)
    && (query.stageEnteredBeforeMs === undefined || change.stageEnteredAtMs < query.stageEnteredBeforeMs);
}

function queryPage(projectId: string, query: ChangeListQuery): ChangeQueryPage {
  const inserted = window.queryNewChanges.filter(change => change.projectId === projectId);
  if (window.queryExpire && query.cursor) { window.queryExpire = false; throw new Error("CHANGE_CURSOR_EXPIRED"); }
  if (query.page !== undefined) {
    const candidates = Array.from({ length: window.listCount ?? 125 }, (_, i) => i)
      .filter(i => !query.search || ("history " + i + " details " + i).includes(query.search));
    const page = Math.min(query.page, Math.max(1, Math.ceil(candidates.length / query.limit)));
    const at = (page - 1) * query.limit;
    return { items: candidates.slice(at, at + query.limit).map(i => summary(changeFixture({
      id: "history-" + i, projectId, title: "history " + i, stage: i % 2 ? "Cancelled" : "Done",
      createdAtMs: Date.now() - i * 60000, revision: 1,
    }))), page, matchedCount: candidates.length, totalCount: 125, nextCursor: null, version: "1" };
  }
  if (!query.stage) throw new Error("Board fixture requires a stage");
  const stage = query.stage;
  const total = 100000;
  const base = Math.floor(datasetTime / 60000) * 60000 - 60000 - (stage === "Running" ? 60 * 86400000 : 0);
  const low = query.stageEnteredBeforeMs === undefined ? 0 : Math.max(0, Math.floor((base - query.stageEnteredBeforeMs) / 60000) + 1);
  const high = Math.max(low, query.stageEnteredFromMs === undefined ? total : Math.min(total, Math.floor((base - query.stageEnteredFromMs) / 60000) + 1));
  const candidates = Array.from({ length: Math.max(0, high - low) }, (_, n) => low + n)
    .filter(i => !query.search || ((stage + " change " + i + " details " + i).toLowerCase().includes(query.search.toLowerCase())));
  const scope = JSON.stringify([projectId, stage, query.stageEnteredFromMs, query.stageEnteredBeforeMs]);
  const cursor: unknown = query.cursor ? JSON.parse(query.cursor) : null;
  if (cursor !== null && (!isRecord(cursor) || cursor.scope !== scope || typeof cursor.at !== "number")) throw new Error("Change cursor does not belong to this query");
  const extras = inserted.filter(change => change.stage === stage && matchesTime(change, query));
  const changes = [...extras.map(change => ({ ...changeFixture(change), hasDescription: true, stageEnteredAtMs: change.stageEnteredAtMs })),
    ...candidates.map(i => ({ ...changeFixture({ id: stage + "-" + i, projectId, title: stage + " change " + i, stage, revision: 1,
      stageEnteredAtMs: base - i * 60000, stageEntryTimes: {} }), hasDescription: true, stageEnteredAtMs: base - i * 60000 }))]
    .sort((a, b) => b.stageEnteredAtMs - a.stageEnteredAtMs || a.id.localeCompare(b.id));
  const at = isRecord(cursor) && typeof cursor.at === "number" ? cursor.at : 0;
  const end = Math.min(changes.length, at + query.limit);
  return { items: changes.slice(at, end).map(summary), nextCursor: end < changes.length ? JSON.stringify({ scope, at: end }) : null,
    matchedCount: changes.length, totalCount: total + inserted.filter(change => change.stage === stage).length, version: String(revision) };
}

mockIPC(async (command, args) => {
  if (command === "get_projection_invalidation_revision") return revision;
  if (command === "get_change_summary_sync_revisions") {
    return (args as { projectIds: string[] }).projectIds.map(projectId => ({
      projectId, revision: boardRevisions.get(projectId) ?? 1,
    }));
  }
  const unexpected = () => {
    window.unexpectedBoardCommands.push(command);
    throw new Error(`Unexpected Board IPC ${command}`);
  };
  if (!isRecord(args) || typeof args.projectId !== "string") return unexpected();
  const projectId = args.projectId;
  if (command === "get_managed_card_markers") return { prepared: [], merged: [] };
  if (command === "get_orchestration") return {
    snapshot: {
      configuration: { projectId, revision: 0, paused: true, pauseReason: "initial", workLimit: 2, blockedLimit: 2, authorization: null },
      tasks: [], humanStartCount: 0, backpressure: false,
    },
    failure: null,
  };
  if (command === "get_change_query_matches") {
    const { changeIds, queries } = args as { changeIds: string[]; queries: ChangeListQuery[] };
    return queries.map(query => window.queryNewChanges.filter(change =>
      change.projectId === projectId && changeIds.includes(change.id)
      && change.stage === query.stage && matchesTime(change, query)).map(change => change.id));
  }
  if (command === "query_change_counts") {
    const queries = args.queries as ChangeListQuery[];
    window.countLog.push(...queries);
    if (window.queryFailures) throw new Error("simulated query metadata failure");
    return queries.map(query => {
      const page = queryPage(projectId, { ...query, cursor: null });
      return { matchedCount: page.matchedCount, totalCount: page.totalCount };
    });
  }
  if (command !== "query_changes") return unexpected();
  if (!isRecord(args.query)) throw new Error("Invalid Board query");
  const query = args.query as ChangeListQuery;
  window.queryLog.push({ ...query });
  const failed = window.queryFailures;
  const page = queryPage(projectId, query);
  if (failed) throw new Error("simulated query failure");
  return args.deferCounts ? { ...page, matchedCount: 0, totalCount: 0, countsDeferred: true } : page;
}, { shouldMockEvents: true });
