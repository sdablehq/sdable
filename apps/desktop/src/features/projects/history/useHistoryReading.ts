import { useEffect, useRef, useState, type RefObject } from "react";
import { useStore } from "zustand";
import { getChangeHistory, getChangeHistoryDetail, getChangeHistoryMembers, getChangeHistoryNodes, getChangeHistoryNodesById, getChangeHistorySteps } from "../../../lib/desktop";
import { useHistoryScrollAnchor } from "./useHistoryScrollAnchor";
import { AppResponseError } from "../../../lib/errors";
import { ERROR_CODES } from "../../../lib/errorCatalog";
import { ordinaryProjectionReadsPaused } from "../../../actions/readAdmission";
import { useProjectScope } from "../../../state/project/useProjectStore";
import { createHistoryReadingData, emptyHistoryPage, type HistoryPageData, type HistoryReadingData } from "../../../state/project/historyData";
import { historyReadOwner, holdHistoryRequest, observeHistoryRevision, readHistoryData, retainHistoryRead, scheduleHistoryRead, updateHistoryData, type HistoryPageLocation } from "../../../state/project/historyReads";
import type { Change } from "../../../types/change";
import type { HistoryCursor, HistoryMemberCursor, HistoryMemberTarget, HistoryNodeCursor, HistoryReadMetadata, HistoryReadPage, HistoryStepCursor, HistoryStepLine, HistorySummary, HistoryTimelineNode } from "../../../types/history";

export interface ReadingSlot<T, C> extends HistoryPageData<T, C> { request: number; retry: (() => void) | null }
type PageLocation = HistoryPageLocation;
const locationKey = (location: PageLocation) => JSON.stringify(location);
function versionChanged(error: unknown) { return error instanceof AppResponseError && error.code === ERROR_CODES.historyVersionChanged; }
function upsert<T>(previous: T[], incoming: T[], id: (item: T) => string): T[] {
  const positions = new Map(previous.map((item, index) => [id(item), index]));
  const result = [...previous];
  for (const item of incoming) {
    const index = positions.get(id(item));
    if (index === undefined) { positions.set(id(item), result.length); result.push(item); } else result[index] = item;
  }
  return result;
}
function pageAt<T, C>(data: HistoryReadingData, location: PageLocation): HistoryPageData<T, C> {
  const value = typeof location === "string" ? data[location] : data[location[0]][location[1]];
  return (value as HistoryPageData<T, C> | undefined) ?? emptyHistoryPage<T, C>();
}
function withPage<T, C>(data: HistoryReadingData, location: PageLocation, page: HistoryPageData<T, C>): HistoryReadingData {
  return typeof location === "string" ? { ...data, [location]: page }
    : { ...data, [location[0]]: { ...data[location[0]], [location[1]]: page } };
}

export function useHistoryReading(change: Change, active: boolean, root: RefObject<HTMLElement | null>) {
  const scope = useProjectScope(change.projectId);
  const owner = historyReadOwner(scope, change.id);
  const view = useStore(scope.store, () => readHistoryData(scope, change.id));
  const capture = useHistoryScrollAnchor(root, active);
  const [mode, setMode] = useState<"timeline" | "raw">("timeline");
  const identity = `${change.projectId}:${change.id}`;
  const current = useRef({ identity, active, mode });
  current.current.active = active; current.current.mode = mode;
  const consumeRef = useRef<() => void>(() => {});
  const data = () => readHistoryData(scope, change.id);
  const version = () => data().metadata?.historyVersion;
  const visible = () => current.current.identity === identity && current.current.active;
  const valid = (epoch: number) => owner.epoch === epoch;
  function publish(update: (value: HistoryReadingData) => HistoryReadingData) {
    if (visible()) capture();
    updateHistoryData(scope, change.id, update);
  }
  function reset() {
    owner.epoch++; owner.requests.clear(); owner.retries.clear();
    owner.dirty = { timeline: false, raw: false }; owner.refreshing.clear();
    publish(() => createHistoryReadingData());
    scheduleHistoryRead(scope, change.id);
  }
  function failure(reason: unknown) {
    if (!versionChanged(reason)) return false;
    reset();
    return true;
  }
  function accepts(meta: HistoryReadMetadata) {
    if (meta.projectId !== change.projectId || meta.changeId !== change.id) throw new Error("History response belongs to another Change");
    if (data().metadata && meta.historyVersion !== version()) {
      reset(); return false;
    }
    return true;
  }
  function requestFor(key: string) {
    const request = (owner.requests.get(key) ?? 0) + 1;
    owner.requests.set(key, request);
    return request;
  }
  async function page<T, C>(location: PageLocation, cursor: C | null, read: () => Promise<HistoryReadPage<T, C>>, id: (item: T) => string, preserveCursor = false, resumeStepNodeId?: string) {
    if (!visible() || ordinaryProjectionReadsPaused() || pageAt(data(), location).pending) return false;
    const key = locationKey(location), epoch = owner.epoch, request = requestFor(key);
    const owns = () => valid(epoch) && owner.requests.get(key) === request;
    const release = holdHistoryRequest(scope, change.id);
    owner.retries.set(key, { kind: "page", location, cursor, read, identify: item => id(item as T), preserveCursor, resumeStepNodeId });
    publish(currentData => withPage(currentData, location, { ...pageAt<T, C>(currentData, location), pending: true, error: null }));
    try {
      const next = await read();
      if (!owns() || !accepts(next)) return false;
      owner.retries.delete(key);
      publish(currentData => {
        const slot = pageAt<T, C>(currentData, location);
        const known = new Set(slot.items.map(id));
        return withPage({ ...currentData, metadata: next }, location, {
          ...slot, items: upsert(slot.items, preserveCursor ? next.items.filter(item => known.has(id(item))) : next.items, id),
          ...(preserveCursor ? {} : { nextCursor: next.nextCursor, endCursor: next.endCursor }), loaded: true, error: null,
        });
      });
      return true;
    } catch (reason) {
      if (!owns()) return false;
      if (!failure(reason)) publish(currentData => withPage(currentData, location, { ...pageAt<T, C>(currentData, location), error: reason }));
      return false;
    } finally {
      if (owns()) publish(currentData => withPage(currentData, location, { ...pageAt<T, C>(currentData, location), pending: false }));
      release();
    }
  }
  function mainPage(cursor: HistoryNodeCursor | null = null) {
    return page("main", cursor, () => getChangeHistoryNodes(change.projectId, change.id, cursor), (node: HistoryTimelineNode) => node.id);
  }
  function rawPage(cursor: HistoryCursor | null = null) {
    return page("raw", cursor, () => getChangeHistory(change.projectId, change.id, cursor), (summary: HistorySummary) => summary.eventId);
  }
  function expose<T, C>(location: PageLocation): ReadingSlot<T, C> {
    const key = locationKey(location);
    return { ...pageAt<T, C>(data(), location), request: owner.requests.get(key) ?? 0,
      retry: owner.retries.has(key) ? () => void retry(key) : null };
  }
  function stepSlot(nodeId: string) { return expose<HistoryStepLine, HistoryStepCursor>(["steps", nodeId]); }
  function memberKey(target: HistoryMemberTarget) { return target.kind === "node" ? `node:${target.nodeId}` : `execution:${target.executionId}`; }
  function memberSlot(target: HistoryMemberTarget) { return expose<HistorySummary, HistoryMemberCursor>(["members", memberKey(target)]); }
  function stepPage(nodeId: string, cursor: HistoryStepCursor | null = null, preserve = false, resumeStepNodeId?: string) {
    const expected = version(); if (expected === undefined) return Promise.resolve(false);
    return page(["steps", nodeId], cursor, () => getChangeHistorySteps(change.projectId, change.id, expected, nodeId, cursor), step => step.id, preserve, resumeStepNodeId);
  }
  function memberPage(target: HistoryMemberTarget, cursor: HistoryMemberCursor | null = null, preserve = false) {
    const expected = version(); if (expected === undefined) return Promise.resolve();
    return page(["members", memberKey(target)], cursor, () => getChangeHistoryMembers(change.projectId, change.id, expected, target, cursor), summary => summary.eventId, preserve);
  }
  async function detail(eventId: string, force = false) {
    const expected = version();
    if (!visible() || ordinaryProjectionReadsPaused() || expected === undefined) return;
    const slot = data().details[eventId];
    if (slot?.pending || !force && slot?.value) return;
    const key = `detail:${eventId}`, epoch = owner.epoch, request = requestFor(key);
    const owns = () => valid(epoch) && owner.requests.get(key) === request && version() === expected;
    const release = holdHistoryRequest(scope, change.id);
    publish(currentData => ({ ...currentData, details: { ...currentData.details, [eventId]: { ...currentData.details[eventId], pending: true, error: null } } }));
    try {
      const result = await getChangeHistoryDetail(change.projectId, change.id, eventId, expected);
      if (!owns()) return;
      if (result.projectId !== change.projectId || result.changeId !== change.id || result.eventId !== eventId || result.historyVersion !== expected) throw new Error("History detail scope mismatch");
      publish(currentData => ({ ...currentData, details: { ...currentData.details, [eventId]: { value: result, pending: false, error: null } } }));
    } catch (reason) {
      if (owns() && !failure(reason)) publish(currentData => ({ ...currentData, details: { ...currentData.details,
        [eventId]: { ...currentData.details[eventId], pending: false, error: reason } } }));
    } finally {
      if (owns() && data().details[eventId]?.pending) publish(currentData => ({ ...currentData, details: { ...currentData.details,
        [eventId]: { ...currentData.details[eventId], pending: false, error: currentData.details[eventId]?.error ?? null } } }));
      release();
    }
  }
  function loadCurrent() {
    const selected = current.current.mode;
    const slot = selected === "timeline" ? data().main : data().raw;
    if (!slot.pending && visible() && !ordinaryProjectionReadsPaused()) owner.dirty[selected] = false;
    return selected === "timeline" ? mainPage() : rawPage();
  }
  function visibleIds() {
    if (!visible()) return [];
    const container = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    const bounds = container?.getBoundingClientRect() ?? root.current?.getBoundingClientRect();
    return [...(root.current?.querySelectorAll<HTMLElement>("[data-node-id]") ?? [])].filter(element => {
      const box = element.getBoundingClientRect(); return element.querySelector('[aria-expanded="true"]') || bounds && box.bottom > bounds.top && box.top < bounds.bottom;
    }).slice(0, 100).map(element => element.dataset.nodeId!);
  }
  async function refreshNodes(ids: string[]): Promise<boolean> {
    const slot = data().nodeRefresh, expected = version();
    if (expected === undefined || !visible() || ordinaryProjectionReadsPaused() || slot.pending) return false;
    const key = "nodeRefresh", epoch = owner.epoch, request = requestFor(key);
    const owns = () => valid(epoch) && owner.requests.get(key) === request && version() === expected;
    const release = holdHistoryRequest(scope, change.id);
    owner.retries.set(key, { kind: "nodes", ids });
    publish(currentData => ({ ...currentData, nodeRefresh: { ...currentData.nodeRefresh, pending: true } }));
    try {
      const result = await getChangeHistoryNodesById(change.projectId, change.id, expected, ids);
      if (!owns() || !accepts(result)) return false;
      owner.retries.delete(key);
      publish(currentData => ({ ...currentData, metadata: result, main: { ...currentData.main, items: upsert(currentData.main.items, result.items, node => node.id) }, nodeRefresh: { pending: true, error: null } }));
      return true;
    } catch (reason) {
      if (owns() && !failure(reason)) publish(currentData => ({ ...currentData, nodeRefresh: { pending: true, error: reason } }));
      return false;
    } finally {
      if (owns()) publish(currentData => ({ ...currentData, nodeRefresh: { ...currentData.nodeRefresh, pending: false } }));
      release();
    }
  }
  async function retry(key: string) {
    const request = owner.retries.get(key);
    if (!request) return;
    const epoch = owner.epoch;
    if (request.kind === "page") {
      if (await page(request.location, request.cursor, request.read, request.identify, request.preserveCursor, request.resumeStepNodeId)
        && request.resumeStepNodeId && valid(epoch)) await stepTail(request.resumeStepNodeId, epoch);
      return;
    }
    if (!await refreshNodes(request.ids) || !valid(epoch)) return;
    if (!visible() || current.current.mode !== "timeline") { owner.dirty.timeline = true; scheduleHistoryRead(scope, change.id); return; }
    if (!owner.refreshing.has("timeline")) await refresh(!owner.dirty.timeline);
  }
  async function stepTail(nodeId: string, epoch: number) {
    if (!valid(epoch)) return;
    const slot = stepSlot(nodeId);
    if (!visible() || current.current.mode !== "timeline" || slot.pending) { owner.dirty.timeline = true; scheduleHistoryRead(scope, change.id); return; }
    if (!slot.nextCursor && !slot.error) await stepPage(nodeId, slot.endCursor);
  }
  async function refreshSteps(nodeId: string, count: number, epoch: number) {
    if (!visible()) return;
    const slot = stepSlot(nodeId);
    if (slot.error) { await retry(locationKey(["steps", nodeId])); return; }
    if (!slot.loaded) { if (count > 0) await stepPage(nodeId); return; }
    const container = root.current?.closest<HTMLElement>(".stage-book__page-scroll");
    const bounds = container?.getBoundingClientRect();
    const firstVisible = [...(root.current?.querySelectorAll<HTMLElement>(`[data-node-id="${CSS.escape(nodeId)}"] [data-step-id]`) ?? [])].find(element => {
      const box = element.getBoundingClientRect(); return bounds && box.bottom > bounds.top && box.top < bounds.bottom;
    });
    const index = slot.items.findIndex(step => step.id === firstVisible?.dataset.stepId);
    const previous = index > 0 ? slot.items[index - 1] : null;
    const cursor: HistoryStepCursor | null = previous ? { projectId: change.projectId, changeId: change.id,
      historyVersion: version()!, nodeId, firstSequence: previous.firstSequence, stepId: previous.id } : null;
    if (slot.items.length) await stepPage(nodeId, cursor, true, nodeId);
    await stepTail(nodeId, epoch);
  }
  async function refreshMembers(target: HistoryMemberTarget) {
    const slot = memberSlot(target);
    if (slot.error) { await retry(locationKey(["members", memberKey(target)])); return; }
    if (!slot.loaded || !slot.nextCursor) await memberPage(target, slot.endCursor);
  }
  async function refresh(skipNodes = false) {
    if (!visible() || ordinaryProjectionReadsPaused() || owner.refreshing.has(current.current.mode)) return;
    const selectedSlot = current.current.mode === "timeline" ? data().main : data().raw;
    if (selectedSlot.pending || data().nodeRefresh.pending || Object.values(data().details).some(slot => slot.pending)
      || current.current.mode === "timeline" && [...Object.values(data().steps), ...Object.values(data().members)].some(slot => slot.pending)) return;
    const epoch = owner.epoch, selectedMode = current.current.mode;
    owner.refreshing.add(selectedMode); owner.dirty[selectedMode] = false;
    let completed = false;
    try {
      const slot = selectedMode === "timeline" ? data().main : data().raw;
      if (slot.error) { await retry(locationKey(selectedMode === "timeline" ? "main" : "raw")); completed = true; return; }
      if (!slot.loaded) { await loadCurrent(); completed = true; return; }
      if (selectedMode === "timeline") {
        if (!skipNodes) await refreshNodes(visibleIds());
        if (!valid(epoch) || !visible() || current.current.mode !== selectedMode) return;
        if (!data().main.nextCursor && !data().main.error) await mainPage(data().main.endCursor);
      } else if (!data().raw.nextCursor && !data().raw.error) await rawPage(data().raw.endCursor);
      else if (!data().raw.error) await page("raw", null, () => getChangeHistory(change.projectId, change.id), summary => summary.eventId, true);
      if (!valid(epoch) || !visible() || current.current.mode !== selectedMode) return;
      for (const element of [...(root.current?.querySelectorAll<HTMLElement>("[data-detail-id]") ?? [])].slice(0, 100)) {
        if (element.dataset.detailId) void detail(element.dataset.detailId, true);
      }
      for (const nodeId of selectedMode === "timeline" ? visibleIds() : []) {
        const node = data().main.items.find(item => item.id === nodeId);
        if (!node || !root.current?.querySelector(`[data-node-id="${CSS.escape(nodeId)}"] [aria-expanded="true"]`)) continue;
        if (!root.current?.querySelector(`[data-detail-id="${CSS.escape(node.anchorEventId)}"]`)) void detail(node.anchorEventId, true);
        await refreshSteps(nodeId, node.stepCount, epoch);
        if (!valid(epoch) || !visible() || current.current.mode !== selectedMode) return;
        await refreshMembers({ kind: "node", nodeId });
        if (!valid(epoch) || !visible() || current.current.mode !== selectedMode) return;
        if (node.content.kind === "action" && root.current?.querySelector(`[data-node-id="${CSS.escape(nodeId)}"] [data-execution-id]`)) {
          await refreshMembers({ kind: "execution", executionId: node.content.executionId });
        }
      }
      completed = true;
    } finally {
      if (valid(epoch)) {
        if (!completed) owner.dirty[selectedMode] = true;
        owner.refreshing.delete(selectedMode);
        scheduleHistoryRead(scope, change.id);
      }
    }
  }
  function consume() {
    if (!visible() || ordinaryProjectionReadsPaused()) return;
    const slot = current.current.mode === "timeline" ? data().main : data().raw;
    if (!slot.loaded && !slot.error) void loadCurrent();
    else if (owner.dirty[current.current.mode]) void refresh();
  }
  consumeRef.current = consume;
  useEffect(() => retainHistoryRead(scope, change.id, () => consumeRef.current()), [scope, change.id]);
  useEffect(() => {
    current.current = { identity, active, mode };
    observeHistoryRevision(scope, change.id, change.revision);
    consume();
    return () => { if (current.current.identity === identity) current.current.active = false; };
  }, [scope, identity]);
  useEffect(() => { consume(); }, [active, mode]);
  useEffect(() => {
    observeHistoryRevision(scope, change.id, change.revision);
  }, [scope, identity, change.revision]);
  const main = expose<HistoryTimelineNode, HistoryNodeCursor>("main");
  return { ...view, raw: expose<HistorySummary, HistoryCursor>("raw"), main: { ...main, pending: main.pending || view.nodeRefresh.pending,
    error: main.error ?? view.nodeRefresh.error, retry: main.error ? main.retry : view.nodeRefresh.error ? () => void retry("nodeRefresh") : main.retry },
    epoch: owner.epoch, mode, setMode, mainPage, rawPage, stepPage, memberPage, stepSlot, memberSlot, detail };
}
