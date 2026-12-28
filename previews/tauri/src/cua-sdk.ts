import { CuaDriver, DriverError, type CuaDriverLike, type ToolResult } from '@trycua/cua-driver';
import { CallToolResultSchema } from '@modelcontextprotocol/sdk/types.js';
import { appendHandlingError } from '@sdable/node-operations/error-diagnostics';

export interface CuaCall {
  (name: string, args: Record<string, unknown>): Promise<unknown>;
  raw(name: string, args: Record<string, unknown>): Promise<unknown>;
}

function sdkError(error: unknown): unknown {
  if (!DriverError.instanceOf(error)) return error;
  const inner = 'inner' in error ? error.inner : undefined;
  return Object.assign(new Error(
    typeof inner === 'object' && inner !== null && 'reason' in inner
      ? String(inner.reason) : error.message,
    { cause: error },
  ), { code: `CUA_DRIVER_${error.tag}`, data: { tag: error.tag, inner } });
}

function resultEnvelope(name: string, result: ToolResult): Record<string, unknown> {
  let raw: unknown;
  try { raw = JSON.parse(result.rawJson) as unknown; }
  catch (cause) { throw Object.assign(new Error(`Cua ${name} returned invalid raw JSON`, { cause }), { code: 'CUA_INVALID_RESULT' }); }
  try { CallToolResultSchema.parse(raw); }
  catch (cause) {
    throw Object.assign(new Error(`Cua ${name} returned an invalid MCP result`, { cause }), {
      code: 'CUA_INVALID_RESULT', data: { tool: name, result: raw },
    });
  }
  return raw as Record<string, unknown>;
}

function structuredResult(name: string, result: ToolResult): unknown {
  if (result.isError) {
    throw Object.assign(new Error(`Cua ${name}: ${result.text || result.errorCode || 'tool failed'}`, { cause: result }), {
      code: 'CUA_TOOL_ERROR', data: { tool: name, errorCode: result.errorCode, degraded: result.degraded },
    });
  }
  if (result.structuredJson === undefined) {
    throw Object.assign(new Error(`Cua ${name} returned no structured result`, { cause: result }), { code: 'CUA_INVALID_RESULT' });
  }
  try { return JSON.parse(result.structuredJson) as unknown; }
  catch (cause) { throw Object.assign(new Error(`Cua ${name} returned invalid structured JSON`, { cause }), { code: 'CUA_INVALID_RESULT' }); }
}

export function isHostEndpoint(socket: unknown, platform: NodeJS.Platform = process.platform): socket is string {
  if (typeof socket !== 'string' || socket.includes('\0')) return false;
  if (platform !== 'win32') return socket.startsWith('/');
  return /^\\\\\.\\pipe\\sdable-cua-[a-f0-9]{32}$/.test(socket);
}

export async function withCua<T>(socket: string | undefined, operation: (call: CuaCall) => T | Promise<T>, expectedPid?: number): Promise<T> {
  if (!isHostEndpoint(socket)) throw new Error('Native Preview requires a Host-owned Cua endpoint');
  const driver: CuaDriverLike = CuaDriver.connect(socket);
  let ready = false;
  let used = false;
  let active = 0;
  let stopped = false;
  let fatal: unknown;
  let connectedPid = expectedPid;
  const lifetime = new AbortController();
  const inFlight = new Set<Promise<ToolResult>>();
  let rejectDeath!: (error: unknown) => void;
  const death = new Promise<never>((_, reject) => { rejectDeath = reject; });
  let probe: Promise<void> | undefined;
  let heartbeat: ReturnType<typeof setInterval> | undefined;

  const fail = (error: unknown): void => {
    if (fatal !== undefined || stopped) return;
    fatal = sdkError(error);
    lifetime.abort();
    rejectDeath(fatal);
  };
  const checkMetadata = async (timeoutMs: number): Promise<void> => {
    const metadata = await driver.metadata({ signal: AbortSignal.timeout(timeoutMs) });
    if (metadata.driverVersion !== '0.28.2' || !metadata.embedded || metadata.hostBundleId !== 'com.sdable.desktop'
        || !Number.isSafeInteger(metadata.pid) || metadata.pid <= 0
        || (connectedPid !== undefined && metadata.pid !== connectedPid)) {
      throw Object.assign(new Error('Cua endpoint does not belong to the supported Sdable Host'), {
        code: 'CUA_ENDPOINT_MISMATCH',
        data: { driverVersion: metadata.driverVersion, embedded: metadata.embedded, hostBundleId: metadata.hostBundleId,
          pid: metadata.pid, connectedPid },
      });
    }
    connectedPid = metadata.pid;
  };
  const invoke = async (name: string, args: Record<string, unknown>): Promise<ToolResult> => {
    if (stopped || lifetime.signal.aborted) throw Object.assign(new Error('Cua connection ended; observe again before input'), { code: 'CUA_SESSION_ENDED' });
    if (fatal !== undefined) throw fatal;
    if (probe) await probe;
    if (stopped || lifetime.signal.aborted) throw Object.assign(new Error('Cua connection ended; observe again before input'), { code: 'CUA_SESSION_ENDED' });
    if (fatal !== undefined) throw fatal;
    const argumentsJson = JSON.stringify(args);
    if (typeof argumentsJson !== 'string') throw Object.assign(new Error(`Cua ${name} requires JSON arguments`), { code: 'CUA_INVALID_ARGUMENTS' });
    active += 1;
    used = true;
    const deadline = AbortSignal.timeout(45_000);
    const task = driver.callTool(name, argumentsJson, { signal: AbortSignal.any([deadline, lifetime.signal]) });
    inFlight.add(task);
    try { return await task; }
    catch (error) {
      const classified = deadline.aborted
        ? Object.assign(new Error(`Cua ${name} timed out; input was not replayed`, { cause: error }), { code: 'CUA_TIMEOUT' })
        : sdkError(error);
      fail(classified);
      throw classified;
    } finally { inFlight.delete(task); active -= 1; }
  };
  const call = Object.assign(async (name: string, args: Record<string, unknown>): Promise<unknown> => {
    const result = await invoke(name, args);
    return structuredResult(name, result);
  }, { raw: async (name: string, args: Record<string, unknown>): Promise<unknown> => resultEnvelope(name, await invoke(name, args)) });

  let primary: unknown;
  try {
    await checkMetadata(10_000);
    ready = true;
    heartbeat = setInterval(() => {
      if (stopped || active || probe) return;
      probe = checkMetadata(2_000).catch(fail).finally(() => { probe = undefined; });
    }, 1_000);
    return await Promise.race([Promise.resolve().then(() => operation(call)), death]);
  } catch (error) {
    primary = sdkError(error);
    throw primary;
  } finally {
    stopped = true;
    if (heartbeat) clearInterval(heartbeat);
    lifetime.abort();
    if (probe) {
      try { await probe; } catch (error) { primary = primary === undefined ? error : appendHandlingError(primary, error); }
    }
    if (fatal !== undefined && primary === undefined) primary = fatal;
    let drained = true;
    if (inFlight.size > 0) {
      let timer: ReturnType<typeof setTimeout> | undefined;
      try {
        drained = await Promise.race([
          Promise.allSettled([...inFlight]).then(() => true),
          new Promise<false>(resolve => { timer = setTimeout(() => resolve(false), 2_000); }),
        ]);
      } finally { if (timer) clearTimeout(timer); }
      if (!drained) {
        const error = Object.assign(new Error('Cua cancellation did not settle before cleanup'), { code: 'CUA_CLEANUP_TIMEOUT' });
        primary = primary === undefined ? error : appendHandlingError(primary, error);
      }
    }
    if (drained && ready && used) {
      try { await driver.endSession({}, { signal: AbortSignal.timeout(2_000) }); }
      catch (error) { primary = primary === undefined ? sdkError(error) : appendHandlingError(primary, sdkError(error)); }
    }
    if (drained && 'uniffiDestroy' in driver && typeof driver.uniffiDestroy === 'function') {
      try { driver.uniffiDestroy(); }
      catch (error) { primary = primary === undefined ? sdkError(error) : appendHandlingError(primary, sdkError(error)); }
    }
    if (primary !== undefined) throw primary;
  }
}
