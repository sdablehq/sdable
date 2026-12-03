import type { AttemptServiceBinding } from "../../types/runtime";
import type { ProjectStore } from "./projectStore";
import type { RuntimeTarget } from "./runtimeData";

type Publications = { revision: number; project: number; changes: Map<string, number> };
const publications = new WeakMap<ProjectStore, Publications>();
function ownerFor(scope: ProjectStore) {
  let owner = publications.get(scope);
  if (!owner) { owner = { revision: 0, project: 0, changes: new Map() }; publications.set(scope, owner); }
  return owner;
}
function published(scope: ProjectStore, changeIds?: string[]) {
  const owner = ownerFor(scope);
  owner.revision++;
  if (changeIds) for (const id of changeIds) owner.changes.set(id, owner.revision);
  else { owner.project = owner.revision; owner.changes.clear(); }
}
export function serviceReadIsCurrent(scope: ProjectStore, changeId?: string) {
  const owner = ownerFor(scope);
  const revision = () => changeId ? Math.max(owner.project, owner.changes.get(changeId) ?? 0) : owner.revision;
  const observed = revision();
  return () => observed === revision();
}
function bindingKey(binding: AttemptServiceBinding) {
  return JSON.stringify([binding.changeId, binding.attemptId, binding.serviceId]);
}
function mergeServices(previous: AttemptServiceBinding[], incoming: AttemptServiceBinding[], belongs: (value: AttemptServiceBinding) => boolean) {
  const byId = new Map(previous.filter(belongs).map(value => [bindingKey(value), value]));
  return [...previous.filter(value => !belongs(value)), ...incoming.map(value => {
    const old = byId.get(bindingKey(value));
    return old && old.runtimeRevision > value.runtimeRevision ? old : value;
  })];
}
export function projectServiceSnapshot(scope: ProjectStore, previous: AttemptServiceBinding[], incoming: AttemptServiceBinding[]) {
  published(scope);
  return mergeServices(previous, incoming.filter(value => value.projectId === scope.projectId), value => value.projectId === scope.projectId);
}
export function previewServiceSnapshot(scope: ProjectStore, previous: AttemptServiceBinding[], incoming: AttemptServiceBinding[], target: RuntimeTarget) {
  const attempts = new Set(incoming.map(value => value.attemptId));
  if (target.attemptId) attempts.add(target.attemptId);
  published(scope, [target.changeId]);
  return mergeServices(previous, incoming, value => value.projectId === scope.projectId
    && value.changeId === target.changeId && attempts.has(value.attemptId));
}
export function publishServiceReceipt(scope: ProjectStore, changeId: string, bindings: AttemptServiceBinding[]) {
  const incoming = bindings.filter(value => value.projectId === scope.projectId && value.changeId === changeId);
  if (!incoming.length) return;
  const keys = new Set(incoming.map(bindingKey));
  scope.store.setState(state => {
    const attemptServices = mergeServices(state.facts.attemptServices, incoming, value => keys.has(bindingKey(value)));
    published(scope, [changeId]);
    return { facts: { ...state.facts, attemptServices } };
  });
}
