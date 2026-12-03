import { once } from "node:events";
import { productMaterialFromEnvironment } from '../material-inputs/product-materials.ts';
import { existsSync, mkdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { spawnSync } from "node:child_process";
import { createServer, type AddressInfo } from "node:net";
import { logTail } from "@sdable/service-runtime/runtime-log";

delete process.env.SDABLE_NATIVE_ACCEPTANCE;

const root = resolve(import.meta.dirname, "../..");
const provider = join(root, productMaterialFromEnvironment("preview-tauri", process.env, root).paths.stage!, "preview-tauri/provider.mjs");
const runtimeRoot = join(root, ".test-results", "tauri-preview-self");
const firstInstanceKey = "harness::tauri-a";
const secondInstanceKey = "harness::tauri-b";
const outputPath = join(runtimeRoot, "attempts", secondInstanceKey, "captures", "harness.png");
const computerOutputPath = join(runtimeRoot, "attempts", firstInstanceKey, "computer", "harness.png");
const configPath = join(runtimeRoot, "tauri.conf.json");

async function port() {
  const server = createServer();
  try {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    return (server.address() as AddressInfo).port;
  } finally {
    await server[Symbol.asyncDispose]();
  }
}

function call(action: string, request: Record<string, unknown>) {
  const result = spawnSync(process.execPath, [provider, action], {
    cwd: root,
    input: JSON.stringify({ ...request, nativeDriverSocket: process.env.SDABLE_NATIVE_CUA_SOCKET }),
    encoding: "utf8",
    timeout: action === "start" ? 300_000 : 60_000,
  });
  if (result.status !== 0) throw new Error(result.stderr || `${action} exited with ${result.status}`);
  return JSON.parse(result.stdout).result;
}

if (!process.env.SDABLE_NATIVE_CUA_SOCKET) throw new Error("Run native acceptance through the Sdable Host-owned Cua endpoint");
rmSync(runtimeRoot, { recursive: true, force: true });
mkdirSync(runtimeRoot, { recursive: true });
writeFileSync(configPath, JSON.stringify({ identifier: "com.sdable.desktop.preview-acceptance", productName: "Sdable Preview Acceptance" }));
const first = { runtimeRoot, instanceKey: firstInstanceKey };
const second = { runtimeRoot, instanceKey: secondInstanceKey };
let firstStarted = false;
let secondStarted = false;
try {
  const lifecycle = call("start", {
    ...first,
    worktreePath: root,
    workingDirectory: ".",
    startCommand: `pnpm tauri dev --no-watch --config ${configPath}`,
    environment: { VITE_SDABLE_TEST_AUTOMATION: "1" },
    timeoutSeconds: 240,
    webdriverPort: await port(),
    frontendPort: await port(),
    windowTitle: "Sdable Preview — acceptance-a — desktop",
  });
  firstStarted = true;
  if (!lifecycle.nativeSurfaceRef || !lifecycle.endpoint) throw new Error("Tauri provider did not return its native surface and WebDriver endpoint");
  const secondLifecycle = call("start", {
    ...second,
    worktreePath: root,
    workingDirectory: ".",
    startCommand: `pnpm tauri dev --no-watch --config ${configPath}`,
    environment: { VITE_SDABLE_TEST_AUTOMATION: "1" },
    timeoutSeconds: 240,
    webdriverPort: await port(),
    frontendPort: await port(),
    windowTitle: "Sdable Preview — acceptance-b — desktop",
  });
  secondStarted = true;
  const firstPresentation = call("present", first);
  const firstState = JSON.parse(readFileSync(join(runtimeRoot, "attempts", firstInstanceKey, "process.json"), "utf8")).data;
  const secondHiddenState = JSON.parse(readFileSync(join(runtimeRoot, "attempts", secondInstanceKey, "process.json"), "utf8")).data;
  if (!firstState.humanVisible || secondHiddenState.humanVisible) throw new Error("First Tauri presentation did not exclusively select its managed window");
  const secondPresentation = call("present", second);
  const firstHiddenState = JSON.parse(readFileSync(join(runtimeRoot, "attempts", firstInstanceKey, "process.json"), "utf8")).data;
  const secondState = JSON.parse(readFileSync(join(runtimeRoot, "attempts", secondInstanceKey, "process.json"), "utf8")).data;
  if (firstHiddenState.humanVisible || !secondState.humanVisible) throw new Error("Second Tauri presentation did not replace the first managed window");
  const computer = call("computer", { ...first, action: "screenshot", outputPath: computerOutputPath });
  if (!existsSync(computerOutputPath) || statSync(computerOutputPath).size < 1024) throw new Error("Hidden Tauri Computer observation is missing or empty");
  const firstRestoredState = JSON.parse(readFileSync(join(runtimeRoot, "attempts", firstInstanceKey, "process.json"), "utf8")).data;
  const secondRestoredState = JSON.parse(readFileSync(join(runtimeRoot, "attempts", secondInstanceKey, "process.json"), "utf8")).data;
  if (firstRestoredState.humanVisible || !secondRestoredState.humanVisible) throw new Error("Tauri Computer did not restore the Human presentation");
  const refreshed = call("refresh", first);
  const secondRefreshed = call("refresh", second);
  if (!refreshed.endpoint || !secondRefreshed.endpoint) throw new Error("Tauri provider refresh did not preserve multi-instance readiness");
  call("capture", { ...second, outputPath });
  if (!existsSync(outputPath) || statSync(outputPath).size < 1024) throw new Error("Tauri provider capture is missing or empty");
  const logs = logTail(join(runtimeRoot, "attempts", secondInstanceKey, "runtime.log"), 80);
  call("stop", first);
  firstStarted = false;
  if (existsSync(join(runtimeRoot, "attempts", firstInstanceKey, "process.json"))) throw new Error("Stopped instance retained its runtime record");
  if (!call("refresh", second).endpoint) throw new Error("Stopping first instance affected the second");
  call("capture", { ...second, outputPath });
  process.stdout.write(`${JSON.stringify({ lifecycle, secondLifecycle, firstPresentation, secondPresentation, computer, computerBytes: statSync(computerOutputPath).size, refreshed, secondRefreshed, capture: outputPath, captureBytes: statSync(outputPath).size, logTail: logs.split(/\r?\n/).slice(-8) }, null, 2)}\n`);
} catch (error) {
  for (const instanceKey of [firstInstanceKey, secondInstanceKey]) {
    const logPath = join(runtimeRoot, "attempts", instanceKey, "runtime.log");
    if (existsSync(logPath)) process.stderr.write(readFileSync(logPath, "utf8"));
  }
  throw error;
} finally {
  if (secondStarted) call("stop", second);
  if (firstStarted) call("stop", first);
}
