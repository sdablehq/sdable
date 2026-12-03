import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { closeSync, existsSync, openSync, readFileSync, readSync, readdirSync, realpathSync, statSync } from "node:fs";
import { open } from "node:fs/promises";
import { createDomainApi, validateRunRequest } from "./domain-api.ts";
import { inspectRunSelection } from "../runner/selection.ts";
import { isFormalV1Run } from "../reporters/allure-results.ts";

import type { AddressInfo } from "node:net";
import type { ReportEvent, ReportRun } from "../reporters/types.ts";
import type { RunRead, RunListEntry, ReportStatus, WorkbenchOptions, WorkbenchRunHandle, WorkbenchServer } from "./types.ts";
import { failureMessage, failureProperty } from "../contracts/value.ts";

const defaultRoot = fileURLToPath(new URL("../..", import.meta.url));
const runIdPattern = /^[a-zA-Z0-9_-]{1,100}$/;
const mime: Record<string, string> = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8", ".svg": "image/svg+xml", ".png": "image/png", ".ico": "image/x-icon" };

function failure(statusCode: number, message: string, extra: Record<string, unknown> = {}) {
  return Object.assign(new Error(message), { statusCode, ...extra });
}

function json(response: http.ServerResponse, status: number, value: unknown) {
  response.writeHead(status, { "content-type": "application/json; charset=utf-8", "cache-control": "no-store", "x-content-type-options": "nosniff" });
  response.end(JSON.stringify(value));
}

function safeFile(base: string, relative: unknown) {
  if (typeof relative !== "string" || relative.includes("\\") || relative.includes("\0") || relative.startsWith("/") || relative.split("/").some(part => part === ".." || part === "." || !part)) throw failure(400, "路径无效");
  const baseReal = realpathSync(base);
  const candidate = path.resolve(baseReal, relative);
  if (!candidate.startsWith(`${baseReal}${path.sep}`)) throw failure(400, "路径超出允许范围");
  const real = realpathSync(candidate);
  if (!real.startsWith(`${baseReal}${path.sep}`) || !statSync(real).isFile()) throw failure(400, "路径超出允许范围");
  return real;
}

function readBounded(file: string, limit = 2 * 1024 * 1024) {
  if (statSync(file).size > limit) throw failure(413, "文件超过读取上限");
  return readFileSync(file, "utf8");
}

function readEventTail(file: string, limit = 512 * 1024): ReportEvent[] {
  if (!existsSync(file)) return [];
  const size = statSync(file).size;
  const start = Math.max(0, size - limit);
  const descriptor = openSync(file, "r");
  const buffer = Buffer.alloc(size - start);
  try { readSync(descriptor, buffer, 0, buffer.length, start); } finally { closeSync(descriptor); }
  const lines = buffer.toString("utf8").split("\n");
  if (start) lines.shift();
  if (lines.at(-1) !== "") lines.pop();
  else lines.pop();
  return lines.filter(Boolean).slice(-250).map(line => JSON.parse(line) as ReportEvent);
}

async function body(request: http.IncomingMessage): Promise<unknown> {
  const chunks: Buffer[] = [];
  let bytes = 0;
  for await (const chunk of request as AsyncIterable<Buffer>) {
    bytes += chunk.length;
    if (bytes > 8 * 1024 * 1024) throw failure(413, "请求体过大");
    chunks.push(chunk);
  }
  try { return JSON.parse(Buffer.concat(chunks).toString("utf8")); } catch { throw failure(400, "JSON 无效"); }
}

function reportUrl(root: string, runId: string, reportPath: unknown) {
  if (typeof reportPath !== "string" || !path.isAbsolute(reportPath)) return null;
  const reports = path.join(root, ".test-results", "runs", runId, "reports");
  if (!existsSync(reports)) return null;
  try {
    const relative = path.relative(realpathSync(reports), realpathSync(reportPath));
    const parts = relative.split(path.sep);
    if (parts.length !== 3 || parts[1] !== "report" || parts[2] !== "apps/desktop/index.html" || !runIdPattern.test(parts[0]!)) return null;
    return `/reports/${encodeURIComponent(runId)}/${encodeURIComponent(parts[0]!)}/index.html`;
  } catch { return null; }
}

function runDirectory(root: string, runId: string) {
  if (!runIdPattern.test(runId)) throw failure(400, "Run ID 无效");
  const runs = path.join(root, ".test-results", "runs");
  if (!existsSync(runs)) throw failure(404, "Run 不存在");
  const directory = path.join(runs, runId);
  if (!existsSync(directory) || realpathSync(path.dirname(realpathSync(directory))) !== realpathSync(runs)) throw failure(404, "Run 不存在");
  return directory;
}

export function readRun(root: string, runId: string): RunRead {
  const directory = runDirectory(root, runId);
  const summary = JSON.parse(readBounded(path.join(directory, "summary.json"), 32 * 1024 * 1024)) as ReportRun;
  if (summary.runId !== runId) throw failure(500, "Run 记录身份不一致");
  if (!isFormalV1Run(summary)) throw failure(410, "开发期运行记录已过期；原件保留");
  const statusFile = path.join(directory, "report-status.json");
  const reportStatus = existsSync(statusFile) ? JSON.parse(readBounded(statusFile, 128 * 1024)) as ReportStatus : null;
  const events = readEventTail(path.join(directory, "events.jsonl"));
  return { summary, events, reportStatus: reportStatus && { ...reportStatus, reportPath: undefined, url: reportUrl(root, runId, reportStatus.reportPath) } };
}

function listRuns(root: string): RunListEntry[] {
  const runs = path.join(root, ".test-results", "runs");
  if (!existsSync(runs)) return [];
  return readdirSync(runs).filter(id => runIdPattern.test(id)).sort().reverse().slice(0, 100).map(id => {
    try {
      const summary = JSON.parse(readBounded(path.join(runDirectory(root, id), "summary.json"), 32 * 1024 * 1024)) as ReportRun;
      if (summary.runId !== id) throw new Error("Run 记录身份不一致");
      if (!isFormalV1Run(summary)) throw new Error("开发期运行记录已过期；原件保留");
      const { runId, planId, startedAt, endedAt, outcome, state, total, completed } = summary;
      return { runId, planId, startedAt, endedAt, outcome, ...(state === undefined ? {} : { state }), total, completed };
    } catch (error) { return { runId: id, readError: failureMessage(error) }; }
  });
}

function validateHost(request: http.IncomingMessage, port: number) {
  const host = request.headers.host;
  if (!host || ![`127.0.0.1:${port}`, `localhost:${port}`, `[::1]:${port}`].includes(host)) throw failure(403, "Host 不允许");
  const origin = request.headers.origin;
  if (origin && ![`http://127.0.0.1:${port}`, `http://localhost:${port}`, `http://[::1]:${port}`].includes(origin)) throw failure(403, "Origin 不允许");
  if (request.method !== "GET" && request.method !== "HEAD" && origin !== `http://${host}`) throw failure(403, "写操作需要同源 Origin");
}

export async function createWorkbenchServer({ root = defaultRoot, port = 0, repository, startRun, generateReport, maintenanceService, fixture = false }: WorkbenchOptions = {}): Promise<WorkbenchServer> {
  const repo = repository ?? await import("../catalog/repository.ts");
  const runner = startRun ?? (await import("../runner/execution.ts")).startRun;
  const report = generateReport ?? (await import("../reporters/allure-report.ts")).generateAllureReport;
  const handles = new Map<string, WorkbenchRunHandle>();
  const domain = await createDomainApi({ root, repository: repo, readRun, listRuns, maintenanceService });
  const staticRoot = path.join(root, ".test-results", "workbench");
  const server = http.createServer(async (request, response) => {
    try {
      const activePort = (server.address() as AddressInfo).port;
      validateHost(request, activePort);
      const url = new URL(request.url ?? '/', `http://${request.headers.host}`);
      const pathname = decodeURIComponent(url.pathname);
      if (pathname === "/api/meta" && request.method === "GET") return json(response, 200, { root, fixture });
      if (pathname === "/api/catalog" && request.method === "GET") {
        const loaded = repo.loadCatalog(root);
        return json(response, 200, { ...loaded, schema: repo.catalogSchema });
      }
      const routed = await domain.route(request.method, pathname, () => body(request));
      if (routed) return json(response, routed.status, routed.value);
      if (pathname === "/api/runs" && request.method === "GET") return json(response, 200, { runs: listRuns(root) });
      if (pathname === "/api/runs" && request.method === "POST") {
        const value = validateRunRequest(await body(request));
        const admission = inspectRunSelection({ ...value, root, repository: repo });
        if (!admission.canStart) throw failure(422, "所选范围没有可运行的测试，请先维护用例", { diagnostics: admission.diagnostics });
        const handle = await runner({ ...value, root, options: admission.options, report: true });
        handles.set(handle.runId, handle);
        handle.completion.finally(() => handles.delete(handle.runId)).catch(() => {});
        return json(response, 202, { runId: handle.runId });
      }
      const match = /^\/api\/runs\/([^/]+)(?:\/(cancel|report))?$/.exec(pathname);
      if (match) {
        const runId = match[1]!; const action = match[2];
        if (request.method === "GET" && !action) return json(response, 200, { ...readRun(root, runId), activeHere: handles.has(runId) });
        if (request.method === "POST" && action === "cancel") {
          const handle = handles.get(runId);
          if (!handle) throw failure(409, "此服务没有可取消的活动 Run");
          await handle.cancel();
          return json(response, 202, { runId, requested: true });
        }
        if (request.method === "POST" && action === "report") {
          const directory = runDirectory(root, runId);
          const reportPath = await report(directory);
          return json(response, 200, { url: reportUrl(root, runId, reportPath) });
        }
      }
      if (pathname === "/api/source" && request.method === "GET") {
        const source = url.searchParams.get("path");
        const { catalog } = repo.loadCatalog(root);
        if (!catalog.definitions.some(definition => definition.steps?.some(step => step.source === source))) throw failure(404, "源码未绑定到 Catalog");
        const file = safeFile(root, source);
        const size = statSync(file).size;
        const descriptor = await open(file, "r");
        try {
          const buffer = Buffer.alloc(Math.min(size, 64 * 1024));
          const { bytesRead } = await descriptor.read(buffer, 0, buffer.length, 0);
          return json(response, 200, { path: source, text: buffer.subarray(0, bytesRead).toString("utf8"), truncated: size > bytesRead });
        } finally { await descriptor.close(); }
      }
      const reportMatch = /^\/reports\/([^/]+)\/([^/]+)\/index\.html$/.exec(pathname);
      if (reportMatch && request.method === "GET") {
        const runId = reportMatch[1]!; const generation = reportMatch[2]!;
        if (!runIdPattern.test(generation)) throw failure(400, "报告路径无效");
        const { reportStatus } = readRun(root, runId);
        if (reportStatus?.url !== pathname) throw failure(404, "报告不存在");
        const file = safeFile(path.join(runDirectory(root, runId), "reports"), `${generation}/report/index.html`);
        response.writeHead(200, { "content-type": "text/html; charset=utf-8", "content-security-policy": "default-src 'self' 'unsafe-inline' data: blob:; connect-src 'none'", "x-content-type-options": "nosniff" });
        return response.end(readFileSync(file));
      }
      if (request.method === "GET" && !pathname.startsWith("/api/")) {
        const relative = pathname === "/" ? "apps/desktop/index.html" : pathname.slice(1);
        const file = safeFile(staticRoot, relative);
        response.writeHead(200, { "content-type": mime[path.extname(file)] ?? "application/octet-stream", "x-content-type-options": "nosniff" });
        return response.end(readFileSync(file));
      }
      throw failure(404, "资源不存在");
    } catch (error) {
      if (!response.headersSent) json(response, Number(failureProperty(error, "statusCode") ?? (failureProperty(error, "code") === "ENOENT" ? 404 : 500)), { error: failureMessage(error), diagnostics: failureProperty(error, 'diagnostics'), current: failureProperty(error, 'current'), code: failureProperty(error, 'code'), requiredScenarioIds: failureProperty(error, 'requiredScenarioIds') });
      else response.destroy(error instanceof Error ? error : new Error(String(error)));
    }
  });
  await new Promise<void>((resolve, reject) => { server.once("error", reject); server.listen(port, "127.0.0.1", resolve); });
  const shutdown = async () => {
    const closing = new Promise<void>((resolve, reject) => server.close(error => error ? reject(error) : resolve()));
    await domain.maintenance.shutdown();
    await Promise.allSettled([...handles.values()].map(handle => handle.cancel()));
    await Promise.allSettled([...handles.values()].map(handle => handle.completion));
    await closing;
  };
  return Object.assign(server, { shutdown });
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  await import("./build.ts");
  const port = Number(process.env.SDABLE_WORKBENCH_PORT ?? 4174);
  const server = await createWorkbenchServer({ port });
  console.log(`测试工作台：http://127.0.0.1:${(server.address() as AddressInfo).port}`);
  let closing = false;
  for (const signal of ["SIGINT", "SIGTERM"]) process.on(signal, () => {
    if (closing) return;
    closing = true;
    server.shutdown().then(() => { process.exitCode = 0; }, error => { console.error(error); process.exitCode = 1; });
  });
}
