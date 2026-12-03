import { mkdirSync, readFileSync, rmSync } from 'node:fs';
import { dirname } from 'node:path';
import { withCua, type CuaCall } from './cua-sdk.ts';
import { NATIVE_DRIVER } from '@sdable/preview-contracts/native-driver';
export { NATIVE_DRIVER };

interface Bounds { x: number; y: number; width: number; height: number }
interface DialogFrame { x: number; y: number; w: number; h: number }
interface CuaWindow {
  pid: number;
  window_id: number;
  layer: number;
  title?: string;
  bounds?: Bounds;
}
interface AccessibilityElement {
  element_index: number;
  parent_index?: number;
  role?: string;
  subrole?: string;
  frame?: DialogFrame;
  depth?: number;
  element_token?: string;
}
export interface NativeComputerRequest {
  action: string;
  outputPath: string;
  mainWindowOnly?: boolean;
  nativeDriverSocket?: string;
}
export interface NativeComputerState {
  nativeDriver: string;
  pid: number;
  windowTitle: string;
}
function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}
function record(value: unknown, message: string): Record<string, unknown> {
  if (!isRecord(value)) throw new Error(message);
  return value;
}
function windowsFrom(value: unknown): CuaWindow[] {
  const candidate = Array.isArray(value) ? value : isRecord(value) ? value.windows : undefined;
  if (!Array.isArray(candidate) || candidate.some(item => !isRecord(item)
      || typeof item.pid !== 'number' || typeof item.window_id !== 'number' || typeof item.layer !== 'number')) {
    throw new Error('Invalid Cua window list');
  }
  return candidate as CuaWindow[];
}
function elementsFrom(value: unknown): AccessibilityElement[] {
  if (!Array.isArray(value) || value.some(item => !isRecord(item) || typeof item.element_index !== 'number')) {
    throw new Error('Invalid Cua accessibility elements');
  }
  return value as AccessibilityElement[];
}

export function requireHealth(health: unknown): void {
  if (!isRecord(health)) throw new Error('Unsupported Cua health report');
  if (health.schema_version !== '1' || health.driver_version !== '0.28.2' || health.platform !== 'darwin') throw new Error('Unsupported Cua health report');
  const checks = Array.isArray(health.checks) ? health.checks : [];
  if (checks.some(check => !isRecord(check) || typeof check.name !== 'string')) throw new Error('Invalid Cua health checks');
  if (new Set(checks.map(c => c.name)).size !== checks.length) throw new Error('Duplicate Cua health checks');
  for (const name of ['binary_version', 'platform_supported', 'session_active', 'bundle_identity', 'tcc_accessibility', 'tcc_screen_recording', 'ax_capability']) {
    if (checks.find(c => c.name === name)?.status !== 'pass') throw new Error(`Cua ${name} unavailable; check Native Preview permissions in Settings`);
  }
  if (checks.find(c => c.name === 'bundle_identity')?.data?.bundle_identifier !== 'com.sdable.desktop') throw new Error('Cua belongs to another host');
}
export function selectWindow(
  windows: CuaWindow[],
  pid: number,
  title: string,
  expected: { windowId: number } | null,
  mainOnly: boolean | undefined,
  modalIds: number[] = [],
): CuaWindow {
  const owned = windows.filter(w => w.pid === pid && Number.isSafeInteger(w.window_id) && w.window_id > 0 && w.layer === 0);
  const main = owned.filter(w => w.title === title);
  if (main.length !== 1) throw new Error('Native Preview has no unique main window');
  const dialogs = owned.filter(w => modalIds.includes(w.window_id));
  if (dialogs.length > 1) throw new Error('Multiple native dialogs; observation refused');
  const selected = mainOnly ? main[0] : dialogs[0] ?? main[0];
  if (!selected) throw new Error('Native Preview has no unique main window');
  if (expected && selected.window_id !== expected.windowId) throw new Error('Native window changed; take a fresh screenshot before input');
  return selected;
}
export function modalWindows(windows: CuaWindow[], pid: number, frames: DialogFrame[]): number[] {
  const ids: number[]=[];
  for (const frame of frames) {
    const candidates=windows.filter(w => {
      const bounds = w.bounds;
      return w.pid===pid && w.layer===0 && bounds !== undefined &&
        Math.abs(bounds.x-frame.x)<1 && Math.abs(bounds.y-frame.y)<1 &&
        Math.abs(bounds.width-frame.w)<1 && Math.abs(bounds.height-frame.h)<1;
    });
    if(candidates.length!==1) throw new Error('Native dialog has no unique capture surface; observe again');
    const candidate = candidates[0];
    if (!candidate) throw new Error('Native dialog has no unique capture surface; observe again');
    if(!ids.includes(candidate.window_id))ids.push(candidate.window_id);
  }
  return ids;
}
export function leafDialogFrames(elements: AccessibilityElement[]): DialogFrame[] {
  const byIndex = new Map(elements.map(element => [element.element_index, element]));
  const dialogs = elements.filter(element => element.role === 'AXDialog' || element.role === 'AXSheet'
    || element.subrole === 'AXDialog' || element.subrole === 'AXSystemDialog');
  const ancestors = new Set();
  for (const dialog of dialogs) {
    const visited = new Set([dialog.element_index]);
    let parent = dialog.parent_index;
    while (parent !== undefined) {
      if (visited.has(parent)) throw new Error('Invalid native accessibility hierarchy');
      visited.add(parent);
      ancestors.add(parent);
      parent = byIndex.get(parent)?.parent_index;
    }
  }
  return dialogs.filter(dialog => !ancestors.has(dialog.element_index)).map(dialog => {
    if (!dialog.frame) throw new Error('Native dialog has no capture frame');
    return dialog.frame;
  });
}
export function windowElements(elements: AccessibilityElement[]): AccessibilityElement[] {
  const owned = new Set(elements.filter(element => element.role === 'AXWindow' && element.depth === 0).map(element=>element.element_index));
  for (let changed = true; changed;) {
    changed = false;
    for (const element of elements) if (element.parent_index !== undefined && owned.has(element.parent_index) && !owned.has(element.element_index)) {
      owned.add(element.element_index); changed = true;
    }
  }
  return elements.filter(element=>owned.has(element.element_index));
}
export function windowText(markdown: unknown): string {
  let inside = false;
  return String(markdown ?? '').split('\n').filter(line => {
    if (/^- /.test(line)) inside = /^- \[\d+\] AXWindow(?:\s|$)/.test(line);
    return inside;
  }).join('\n');
}
function imageSize(path: string): { width: number; height: number } {
  const bytes = readFileSync(path);
  if (bytes.length < 33 || !bytes.subarray(0, 8).equals(Buffer.from([137,80,78,71,13,10,26,10])) || bytes.toString('ascii',12,16) !== 'IHDR') throw new Error('Cua did not produce a PNG');
  const width = bytes.readUInt32BE(16), height = bytes.readUInt32BE(20);
  if (!width || !height) throw new Error('Empty Cua image');
  return { width, height };
}
export async function nativeComputer(
  request: NativeComputerRequest,
  state: NativeComputerState,
  driverCall?: CuaCall,
) {
  if (request.action !== 'screenshot') throw new Error('Retired native action; use the original Cua tools');
  if (state.nativeDriver !== NATIVE_DRIVER) throw new Error('Native runtime uses a retired driver; stop and restart Preview');
  const operation = async (call: CuaCall) => {
    requireHealth(await call('health_report', {}));
    const choose = async (expected: { windowId: number } | null): Promise<CuaWindow> => {
      const first = await call('list_windows', { pid: state.pid });
      const windows = windowsFrom(first);
      const owned = windows.filter(w => w.pid === state.pid && w.layer === 0 && w.title);
      const frames: DialogFrame[] = [];
      if (!request.mainWindowOnly) for (const window of owned) {
        const tree = record(await call('get_window_state', { pid:state.pid, window_id:window.window_id, include_screenshot:false, max_depth:12, max_elements:1000 }), 'Invalid Cua window state');
        frames.push(...leafDialogFrames(elementsFrom(tree.elements ?? [])));
      }
      const latest = await call('list_windows', {pid:state.pid});
      const current = windowsFrom(latest);
      const modalIds = modalWindows(current,state.pid,frames);
      return selectWindow(current,state.pid,state.windowTitle,expected,request.mainWindowOnly,modalIds);
    };
    const selected = await choose(null);
    mkdirSync(dirname(request.outputPath), { recursive: true });
    const observe = async () => {
      rmSync(request.outputPath,{force:true});
      const result = record(await call('get_window_state', { pid:state.pid, window_id:selected.window_id, max_depth:12, max_elements:1000, screenshot_out_file:request.outputPath }), 'Invalid Cua window state');
      return { result, ...imageSize(request.outputPath) };
    };
    const after = await observe();
    const elements = windowElements(elementsFrom(after.result.elements ?? []));
    const nativeState = {pid:state.pid, outputDirectory:dirname(request.outputPath), elements, tree_markdown:windowText(after.result.tree_markdown), snapshot_id:after.result.snapshot_id, elements_complete:after.result.elements_complete,
      background_input:after.result.background_input, degraded:after.result.degraded, degraded_reason:after.result.degraded_reason,
      escalation:after.result.escalation, window_id:selected.window_id};
    return { windowId: selected.window_id, pid: state.pid, width:after.width,height:after.height, actionResults: [],
      nativeState,
      surface:{windowId:selected.window_id,width:after.width,height:after.height,bounds:selected.bounds,
        elementTokens:elements.map(element=>element.element_token).filter((value): value is string => Boolean(value))} };
  };
  return driverCall ? operation(driverCall) : withCua(request.nativeDriverSocket, operation);
}
