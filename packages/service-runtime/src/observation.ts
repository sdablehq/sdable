import { ManagedJson, readCurrent, readManagedBytes, runtimeIdentity } from './managed-json.ts';
import type { ProcessGroupRecord } from './process-group.ts';
import type { ResourceContext } from './resource-types.ts';
import { NATIVE_DRIVER } from '@sdable/preview-contracts/native-driver';

export const SERVICE_OBSERVATION = 'runtime.service-observation';
export const TAURI_OBSERVATION = 'runtime.preview-tauri-observation';

const observationVersion = 1;

export function observationStorageManifest(bundle: 'web' | 'tauri') {
  const kinds = bundle === 'web' ? [SERVICE_OBSERVATION] : [SERVICE_OBSERVATION, TAURI_OBSERVATION];
  return {
    manifestVersion: 1,
    formats: kinds.map(kind => ({
      kind, scope: 'runtime.instanceKey', currentDataVersion: observationVersion, supportedSources: [], steps: [],
    })),
  };
}

export interface ServiceObservation extends ProcessGroupRecord {
  runId: string;
  endpoint: string | null;
  shell: string;
  ready: boolean;
}

export interface TauriObservation extends ProcessGroupRecord {
  nativeDriver: string;
  humanVisible: boolean;
  pid?: number | null;
  endpoint?: string | null;
  executablePath?: string | null;
  timeoutSeconds?: number | null;
  processIdentityPath?: string | null;
  windowTitle?: string | null;
  computerRevision?: number | null;
  computerSessionId?: string | null;
  computerSurface?: {
    windowId: number;
    width: number;
    height: number;
    elementTokens: string[];
    bounds: { x: number; y: number; width: number; height: number };
  } | null;
  restartingAtMs?: number | null;
  foregroundLease?: string | null;
  foregroundOwner?: { pid: number; started: string } | null;
  interruptedControlLease?: string | null;
}

type Observation = ServiceObservation | TauriObservation;
type ObservationKind = typeof SERVICE_OBSERVATION | typeof TAURI_OBSERVATION;

function record(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

function validateContext(value: unknown): value is ResourceContext {
  if (!record(value) || Object.keys(value).sort().join(',') !== 'resourceHostPath,resourceTicket' ||
      typeof value.resourceHostPath !== 'string' || !value.resourceHostPath ||
      !record(value.resourceTicket) || Object.keys(value.resourceTicket).sort().join(',') !== 'generation,recordPath') return false;
  return typeof value.resourceTicket.recordPath === 'string' && !!value.resourceTicket.recordPath &&
    typeof value.resourceTicket.generation === 'string' && !!value.resourceTicket.generation;
}

function validateProcess(value: Record<string, unknown>): void {
  if (!Number.isSafeInteger(value.supervisorPid) || (value.supervisorPid as number) <= 1 ||
      typeof value.supervisorStartedAt !== 'string' || !value.supervisorStartedAt.trim() ||
      !validateContext(value.resourceContext)) throw new Error('Invalid Bundle process observation');
}

function optionalString(value: Record<string, unknown>, key: string): boolean {
  return value[key] === undefined || value[key] === null || typeof value[key] === 'string';
}

function optional(value: unknown, valid: (item: unknown) => boolean): boolean {
  return value === undefined || value === null || valid(value);
}

function positive(value: unknown): boolean {
  return typeof value === 'number' && Number.isFinite(value) && value > 0;
}

function validComputerSurface(value: unknown): boolean {
  if (!record(value) || Object.keys(value).sort().join(',') !== 'bounds,elementTokens,height,width,windowId' ||
      !Number.isSafeInteger(value.windowId) || (value.windowId as number) <= 0 ||
      !positive(value.width) || !positive(value.height) ||
      !Array.isArray(value.elementTokens) ||
      !value.elementTokens.every(token => typeof token === 'string' && !!token)) return false;
  const bounds = value.bounds;
  return record(bounds) && Object.keys(bounds).sort().join(',') === 'height,width,x,y' &&
    typeof bounds.x === 'number' && Number.isFinite(bounds.x) &&
    typeof bounds.y === 'number' && Number.isFinite(bounds.y) &&
    positive(bounds.width) && positive(bounds.height);
}

function validForegroundOwner(value: unknown): boolean {
  return record(value) && Object.keys(value).sort().join(',') === 'pid,started' &&
    Number.isSafeInteger(value.pid) && (value.pid as number) > 1 &&
    typeof value.started === 'string' && !!value.started.trim();
}

export function validateServiceObservation(value: unknown): asserts value is ServiceObservation {
  if (!record(value) || Object.keys(value).some(key => ![
    'supervisorPid', 'supervisorStartedAt', 'resourceContext', 'runId', 'endpoint', 'shell', 'ready',
  ].includes(key))) throw new Error('Unknown Service observation');
  validateProcess(value);
  if (typeof value.runId !== 'string' || !value.runId ||
      typeof value.ready !== 'boolean' || !optionalString(value, 'endpoint') ||
      typeof value.shell !== 'string') throw new Error('Invalid Service observation');
}

export function validateTauriObservation(value: unknown): asserts value is TauriObservation {
  if (!record(value) || Object.keys(value).some(key => ![
    'supervisorPid', 'supervisorStartedAt', 'resourceContext', 'nativeDriver', 'humanVisible',
    'pid', 'endpoint', 'executablePath', 'timeoutSeconds', 'processIdentityPath', 'windowTitle',
    'computerRevision', 'computerSessionId', 'computerSurface', 'restartingAtMs',
    'foregroundLease', 'foregroundOwner', 'interruptedControlLease',
  ].includes(key))) throw new Error('Unknown Tauri observation');
  validateProcess(value);
  if (value.nativeDriver !== NATIVE_DRIVER) {
    throw new Error('Native runtime uses a retired driver; stop and restart Preview');
  }
  if (
      typeof value.humanVisible !== 'boolean' ||
      !['endpoint','executablePath','processIdentityPath','windowTitle','computerSessionId',
        'foregroundLease','interruptedControlLease'].every(key => optionalString(value, key)) ||
      !optional(value.computerSurface, validComputerSurface) ||
      !optional(value.foregroundOwner, validForegroundOwner)) {
    throw new Error('Invalid Tauri observation');
  }
  if (!optional(value.pid, item => Number.isSafeInteger(item) && (item as number) > 1) ||
      !optional(value.timeoutSeconds, positive) ||
      !['computerRevision','restartingAtMs'].every(key => optional(value[key], item =>
        Number.isSafeInteger(item) && (item as number) >= 0))) throw new Error('Invalid Tauri observation number');
}

function validator(kind: ObservationKind, instanceKey: string) {
  return (value: unknown): asserts value is Observation => {
    if (kind === SERVICE_OBSERVATION) {
      validateServiceObservation(value);
      if (value.runId !== instanceKey) throw new Error('Service observation run identity mismatch');
    } else validateTauriObservation(value);
  };
}

export function openObservation<T extends Observation>(path: string, kind: ObservationKind, instanceKey: string): ManagedJson<T> {
  return ManagedJson.open(path, runtimeIdentity(kind, instanceKey, observationVersion), validator(kind, instanceKey) as (value: unknown) => asserts value is T);
}

export function replaceObservation<T extends Observation>(owner: ManagedJson<T>, value: T): T {
  return owner.update(owner.snapshot().revision, () => value).data;
}

export function upsertObservation<T extends Observation>(path: string, kind: ObservationKind, instanceKey: string, value: T): ManagedJson<T> {
  try {
    const current = openObservation<T>(path, kind, instanceKey);
    replaceObservation(current, value);
    return current;
  } catch (error) {
    if (!(error instanceof Error && 'code' in error && error.code === 'ENOENT')) throw error;
  }
  return ManagedJson.create(path, runtimeIdentity(kind, instanceKey, observationVersion), value, validator(kind, instanceKey) as (value: unknown) => asserts value is T);
}

export function knownTauriObservation(path: string, instanceKey: string): ManagedJson<TauriObservation> | null {
  const raw: unknown = JSON.parse(readManagedBytes(path).toString('utf8'));
  if (!record(raw) || typeof raw.kind !== 'string') throw new Error('Invalid Bundle observation header');
  if (raw.kind === SERVICE_OBSERVATION) {
    readCurrent(path, runtimeIdentity(SERVICE_OBSERVATION, instanceKey, observationVersion), validator(SERVICE_OBSERVATION, instanceKey));
    return null;
  }
  if (raw.kind !== TAURI_OBSERVATION) throw new Error('Unknown Bundle observation kind');
  return openObservation<TauriObservation>(path, TAURI_OBSERVATION, instanceKey);
}
