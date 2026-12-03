import {
  createProjectService, updateProjectService, deleteProjectService, disconnectProjectServiceDependency,
  getProjectRuntimeTargets, setProjectRuntimeTargets, listProjectServices,
  getWorkspacePreparation, setWorkspacePreparation, getChangeRuntimeSelection,
  setChangeRuntimeSelection, getProjectServiceReadiness, inspectTauriPreviewIntegration, applyTauriPreviewIntegration,
} from "../../lib/desktop";
import { commandOutcomeIsUnknown, isNotAdmitted } from "../../lib/errors";
import type { ProjectStore } from "./projectStore";
import type { ChangeRuntimeSelection, ProjectServiceDefinition, ProjectServiceReadiness, ServiceConfigurationInput, TauriPreviewIntegrationPlan } from "../../types/runtime";

export { createServiceConfigurationData, emptyConfigurationRead, idleConfigurationOperation } from "./serviceConfigurationData";
export type { ConfigurationRead, ConfigurationOperation, ServiceConfigurationData } from "./serviceConfigurationData";
import { emptyConfigurationRead, idleConfigurationOperation, type ConfigurationRead, type ConfigurationOperation } from "./serviceConfigurationData";

type ReadKey = "services" | "targets" | "workspace" | `selection:${string}` | "readiness" | `integration:${string}`;
type Request = { generation: number; applied: number; basis: unknown; pending: Promise<void> | null };
const requests = new WeakMap<ProjectStore, Map<ReadKey, Request>>();
const commands = new WeakMap<ProjectStore, Map<string, Promise<unknown>>>();
function requestFor(scope: ProjectStore, key: ReadKey) {
  let entries = requests.get(scope);
  if (!entries) { entries = new Map(); requests.set(scope, entries); }
  let request = entries.get(key);
  if (!request) { request = { generation: 0, applied: -1, basis: undefined, pending: null }; entries.set(key, request); }
  return request;
}
function readValue<T>(scope: ProjectStore, key: ReadKey): ConfigurationRead<T> {
  const data = scope.store.getState().configuration;
  if (key.startsWith("selection:")) return (data.selections[key.slice(10)] ?? emptyConfigurationRead) as ConfigurationRead<T>;
  if (key.startsWith("integration:")) return (data.integrations[key.slice(12)] ?? emptyConfigurationRead) as ConfigurationRead<T>;
  if (key === "readiness") return data.readiness as ConfigurationRead<T>;
  return data[key as "services" | "targets" | "workspace"] as ConfigurationRead<T>;
}
function publish<T>(scope: ProjectStore, key: ReadKey, patch: Partial<ConfigurationRead<T>>) {
  scope.store.setState(current => {
    const configuration = current.configuration;
    const next = { ...readValue<T>(scope, key), ...patch };
    if (key.startsWith("selection:")) return { configuration: { ...configuration, selections: { ...configuration.selections, [key.slice(10)]: next as ConfigurationRead<ChangeRuntimeSelection> } } };
    if (key.startsWith("integration:")) return { configuration: { ...configuration, integrations: { ...configuration.integrations, [key.slice(12)]: next as ConfigurationRead<TauriPreviewIntegrationPlan> } } };
    if (key === "readiness") return { configuration: { ...configuration, readiness: next as ConfigurationRead<ProjectServiceReadiness[]> } };
    return { configuration: { ...configuration, [key]: next } };
  });
}
function receipt<T>(scope: ProjectStore, key: ReadKey, value: T) {
  const request = requestFor(scope, key);
  request.generation += 1;
  request.applied = request.generation;
  publish(scope, key, { value, loaded: true, error: null });
}
function read<T>(scope: ProjectStore, key: ReadKey, query: () => Promise<T>, basis: unknown, retry: boolean) {
  const request = requestFor(scope, key);
  if (request.basis !== basis || retry) { request.basis = basis; request.generation += 1; }
  if (request.pending) return request.pending;
  if (request.applied === request.generation) return Promise.resolve();
  const release = scope.holdRequest();
  publish(scope, key, { loading: true });
  request.pending = Promise.resolve().then(async () => {
    try {
      do {
        const generation = request.generation;
        try {
          const value = await query();
          if (generation !== request.generation) continue;
          publish(scope, key, { value, loaded: true, error: null });
          request.applied = generation;
        } catch (error) {
          if (generation !== request.generation) continue;
          publish(scope, key, { error });
          break;
        }
      } while (request.applied !== request.generation);
    } finally {
      request.pending = null;
      publish(scope, key, { loading: false });
      release();
    }
  });
  return request.pending;
}

export function readServiceCatalog(scope: ProjectStore, basis: unknown = 0, retry = false) {
  return read(scope, "services", () => listProjectServices(scope.projectId), basis, retry);
}
export function readRuntimeTargets(scope: ProjectStore, basis: unknown = 0, retry = false) {
  return read(scope, "targets", () => getProjectRuntimeTargets(scope.projectId), basis, retry);
}
export function readWorkspaceConfiguration(scope: ProjectStore, retry = false) {
  return read(scope, "workspace", () => getWorkspacePreparation(scope.projectId), 0, retry);
}
export function readServiceReadiness(scope: ProjectStore, basis: unknown = 0, retry = false) {
  return read(scope, "readiness", () => getProjectServiceReadiness(scope.projectId), basis, retry);
}
export function readServiceSelection(scope: ProjectStore, changeId: string, retry = false) {
  return read(scope, `selection:${changeId}`, () => getChangeRuntimeSelection(scope.projectId, changeId), 0, retry);
}
function operation(scope: ProjectStore, key: string, patch: Partial<ConfigurationOperation>) {
  scope.store.setState(current => ({ configuration: { ...current.configuration, operations: {
    ...current.configuration.operations, [key]: { ...(current.configuration.operations[key] ?? idleConfigurationOperation), ...patch },
  } } }));
}
function command<T>(scope: ProjectStore, key: string, execute: () => Promise<T>, apply: (value: T) => void, preventUnknownReplay = false): Promise<T> {
  let entries = commands.get(scope);
  if (!entries) { entries = new Map(); commands.set(scope, entries); }
  const pending = entries.get(key);
  if (pending) return pending as Promise<T>;
  const prior = scope.store.getState().configuration.operations[key];
  if (preventUnknownReplay && prior?.uncertain) return Promise.reject(prior.error);
  const release = scope.holdRequest();
  operation(scope, key, { pending: true, error: null, uncertain: false });
  const result = Promise.resolve().then(execute).then(value => {
    apply(value);
    operation(scope, key, { error: null, uncertain: false });
    return value;
  }).catch(error => {
    operation(scope, key, { error, uncertain: !isNotAdmitted(error) && commandOutcomeIsUnknown(error) });
    throw error;
  }).finally(() => {
    entries.delete(key); operation(scope, key, { pending: false });
    if (!preventUnknownReplay || !scope.store.getState().configuration.operations[key]?.uncertain) release();
  });
  entries.set(key, result);
  return result;
}
export function saveServiceConfiguration(scope: ProjectStore, input: ServiceConfigurationInput, existing?: { id: string; revision: number }) {
  return command(scope, existing ? `service:save:${existing.id}` : "service:create", () => existing
    ? updateProjectService(scope.projectId, existing.id, input, existing.revision)
    : createProjectService(scope.projectId, input), value => {
    const services = scope.store.getState().configuration.services.value ?? [];
    receipt(scope, "services", services.some(item => item.id === value.id)
      ? services.map(item => item.id === value.id && item.revision <= value.revision ? value : item)
      : [...services, value]);
  }, !existing);
}
export function saveRuntimeTargets(scope: ProjectStore, targets: string[]) {
  return command(scope, "targets", () => setProjectRuntimeTargets(scope.projectId, targets), value => receipt(scope, "targets", value));
}
export function saveWorkspaceConfiguration(scope: ProjectStore, text: string) {
  return command(scope, "workspace", () => setWorkspacePreparation(scope.projectId, text), value => receipt(scope, "workspace", value));
}
export function saveServiceSelection(scope: ProjectStore, changeId: string, ids: string[], revision: number) {
  return command(scope, `selection:${changeId}`, () => setChangeRuntimeSelection(scope.projectId, changeId, ids, revision), value => {
    receipt(scope, `selection:${changeId}`, value);
  });
}
export function removeServiceConfiguration(scope: ProjectStore, id: string) {
  return command(scope, `service:delete:${id}`, () => deleteProjectService(scope.projectId, id), value => receipt(scope, "services", value));
}
export function removeServiceDependency(scope: ProjectStore, service: ProjectServiceDefinition, dependencyId: string) {
  return command(scope, `service:disconnect:${service.id}:${dependencyId}`, () => disconnectProjectServiceDependency(scope.projectId, service.id, dependencyId, service.revision), value => {
    const services = scope.store.getState().configuration.services.value ?? [];
    receipt(scope, "services", services.map(item => item.id === value.id ? value : item));
  });
}

export function readServiceIntegration(scope: ProjectStore, id: string, retry = false) {
  return read(scope, `integration:${id}`, () => inspectTauriPreviewIntegration(scope.projectId, id), 0, retry);
}
export function applyServiceIntegration(scope: ProjectStore, id: string, revision: string, commandId: string) {
  return command(scope, `integration:${id}`, () => applyTauriPreviewIntegration(scope.projectId, id, revision, commandId), value => receipt(scope, `integration:${id}`, value));
}
