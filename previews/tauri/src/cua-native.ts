export interface NativeScope { pid: number }
export interface NativeToolRequest { name: string; arguments: unknown }
export interface RawCuaCall {
  raw: (name: string, args: Record<string, unknown>) => Promise<unknown>;
}
function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === 'object' && !Array.isArray(value);
}

export class NativeToolRejection extends Error {}

export function validateNativeTarget(
  name: string,
  args: unknown,
  scope: NativeScope,
  names: readonly string[],
): Record<string, unknown> {
  if (!names.includes(name)) throw new NativeToolRejection('Cua tool is outside the Preview capability manifest');
  if (!isRecord(args)) throw new NativeToolRejection('Cua arguments must be an object');
  if (args.pid !== undefined && args.pid !== scope.pid) throw new NativeToolRejection('Cua target is outside the connected Preview process');
  return args.pid === undefined ? {...args,pid:scope.pid} : args;
}
export async function nativeTool(
  request: NativeToolRequest,
  scope: NativeScope,
  call: RawCuaCall | undefined,
  names: readonly string[],
): Promise<unknown> {
  if (!call?.raw) throw new Error('Native tools require the approved persistent Cua connection');
  const args = validateNativeTarget(request.name, request.arguments, scope, names);
  return call.raw(request.name, args);
}

export function sameNativeScope(actual: unknown, expected: unknown): boolean {
  const actualRecord = isRecord(actual) ? actual : undefined;
  const expectedRecord = isRecord(expected) ? expected : undefined;
  return ['pid','startedAt','supervisorPid','supervisorStartedAt','executablePath'].every(key =>
    actualRecord?.[key] !== undefined && actualRecord[key] === expectedRecord?.[key]);
}
