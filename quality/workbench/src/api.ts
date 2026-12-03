export async function api<T>(path: string, method = "GET", value?: unknown): Promise<T> {
  const response = await fetch(path, value === undefined ? { method } : { method, headers: { "content-type": "application/json" }, body: JSON.stringify(value) });
  const result = await response.json() as T & { error?: string };
  if (!response.ok) throw Object.assign(new Error(result.error || `HTTP ${response.status}`), { status: response.status, ...result });
  return result;
}

export function isApiConflict<T>(problem: unknown): problem is Error & { status: 409; current: T } {
  return problem instanceof Error && "status" in problem && problem.status === 409 &&
    "current" in problem && typeof problem.current === "object" && problem.current !== null;
}

export function errorMessage(problem: unknown): string {
  return problem instanceof Error ? problem.message : String(problem);
}
