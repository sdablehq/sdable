import { spawn } from "node:child_process";
import { randomUUID } from "node:crypto";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join, resolve, sep } from "node:path";
import { once } from "node:events";

if (process.env.GITHUB_ACTIONS !== "true" || process.env.RUNNER_ENVIRONMENT !== "github-hosted") {
  throw new Error("Desktop startup test requires an isolated GitHub-hosted runner");
}
const root = resolve("apps/desktop/dist");
const marker = "/startup-" + randomUUID();
const probe = [
  "const marker = '" + marker + "';",
  "let attempts = 0, last = '';",
  "function stage(value) { if (last !== value) { last = value; void fetch(marker + '/' + value).catch(() => {}); } }",
  "stage('script');",
  "window.addEventListener('error', () => stage('page-error'));",
  "async function observe() {",
  "  try {",
  "    const invoke = window.__TAURI__?.core?.invoke;",
  "    if (!invoke) { stage('no-bridge'); throw Error(); }",
  "    const hints = window.__SDABLE_DESKTOP_CAPABILITIES__;",
  `    if (!Object.isFrozen(hints) || hints?.overlayTitleBar !== ${process.platform === "darwin"} || hints?.nativePermissionMode !== '${process.platform === "darwin" ? "systemSettings" : "connection"}') { stage('wrong-capabilities'); throw Error(); }`,
  "    const result = await invoke('get_startup_preparation');",
  "    const state = result?.code === 0 ? result.data : result;",
  "    if (state?.status !== 'ready') {",
  "      const osCode = /os error ([0-9]{1,6})/.exec(JSON.stringify(state?.error ?? {}))?.[1];",
  "      stage('prepare-' + state?.status + '-' + state?.phase + '-' + (state?.error?.code ?? 0) + '-os-' + (osCode ?? 'unknown')); throw Error();",
  "    }",
  "    if (!document.querySelector('#root .app-shell')) { stage('waiting-shell'); throw Error(); }",
  "    const response = await invoke('get_application_configuration');",
  "    const config = response?.code === 0 ? response.data : response;",
  "    if (config?.environment !== 'test') { stage('wrong-environment'); throw Error(); }",
  "    await fetch(marker, { method: 'POST' });",
  "  } catch { if (last === 'script') stage('ipc-failure'); if (++attempts < 240) setTimeout(observe, 250); }",
  "}",
  "void observe();",
].join("\n");
const types: Record<string, string> = {
  ".js": "text/javascript", ".css": "text/css", ".html": "text/html; charset=utf-8",
  ".svg": "image/svg+xml", ".woff2": "font/woff2", ".json": "application/json",
};
let report!: () => void;
let fail!: (reason: Error) => void;
const ready = new Promise<void>((resolve, reject) => { report = resolve; fail = reject; });
const server = createServer(async (request, response) => {
  try {
    if (request.url === marker && request.method === "POST") {
      response.writeHead(204).end();
      report();
      return;
    }
    if (request.url?.startsWith(marker + "/")) {
      const stage = request.url.slice(marker.length + 1);
      if (/^[a-zA-Z0-9_-]{1,96}$/.test(stage)) console.log("Startup stage", stage);
      response.writeHead(204).end();
      return;
    }
    const path = decodeURIComponent(new URL(request.url ?? "/", "http://127.0.0.1").pathname);
    const file = resolve(root, path === "/" ? "index.html" : "." + path);
    if (!file.startsWith(root + sep) || request.method !== "GET") throw Error();
    const body = await readFile(file);
    response.setHeader("content-type", types[extname(file)] ?? "application/octet-stream");
    const index = path === "/" || path === "/index.html";
    if (index) console.log("Serving desktop entry");
    response.end(index ? body.toString().replace("</body>", "<script>" + probe + "</script></body>") : body);
  } catch {
    response.writeHead(404).end();
  }
});
server.listen(1420, "127.0.0.1");
await once(server, "listening");
const child = spawn(process.argv[2] ?? join(process.cwd(), "target/debug", "sdable-desktop" + (process.platform === "win32" ? ".exe" : "")), [], {
  stdio: ["ignore", "ignore", "inherit"],
});
child.once("error", fail);
child.once("exit", (code, signal) => fail(new Error("Desktop exited before startup " + (code ?? signal))));
const timeout = setTimeout(() => fail(new Error("WebView render or test configuration IPC timed out")), 75000);
try {
  await ready;
  console.log("Desktop WebView rendered and returned test configuration");
} finally {
  clearTimeout(timeout);
  if (child.exitCode === null && child.signalCode === null) child.kill();
  server.closeAllConnections();
  server.close();
}
