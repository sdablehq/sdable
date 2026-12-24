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
  "let attempts = 0;",
  "async function observe() {",
  "  try {",
  "    if (!document.querySelector('#root button') || !window.__TAURI__?.core) throw Error();",
  "    const response = await window.__TAURI__.core.invoke('get_application_configuration');",
  "    const config = response?.code === 0 ? response.data : response;",
  "    if (config?.environment !== 'test') throw Error();",
  "    await fetch('" + marker + "', { method: 'POST' });",
  "  } catch { if (++attempts < 240) setTimeout(observe, 250); }",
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
    const path = decodeURIComponent(new URL(request.url ?? "/", "http://127.0.0.1").pathname);
    const file = resolve(root, path === "/" ? "index.html" : "." + path);
    if (!file.startsWith(root + sep) || request.method !== "GET") throw Error();
    const body = await readFile(file);
    response.setHeader("content-type", types[extname(file)] ?? "application/octet-stream");
    response.end(path === "/" ? body.toString().replace("</body>", "<script>" + probe + "</script></body>") : body);
  } catch {
    response.writeHead(404).end();
  }
});
server.listen(1420, "127.0.0.1");
await once(server, "listening");
const child = spawn(join(process.cwd(), "target/debug", "sdable-desktop" + (process.platform === "win32" ? ".exe" : "")), [], {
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
