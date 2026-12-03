#!/usr/bin/env node
import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync, lstatSync, mkdirSync, mkdtempSync, readFileSync, readlinkSync, realpathSync, statfsSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { homedir, tmpdir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { observeResource, processIdentity, spawnRegistered, stopResource } from "@sdable/service-runtime/process-group";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import { prepareResourceFromHost } from "../fixtures/native/resource-owner.ts";
import { prepareNativePackagedApp } from "./native-packaged-app.ts";
import { evaluate, invoke, safeText, session, waitPreparation, webdriver } from "./native-webdriver.ts";
import { prepareDefinitionCodex } from "./definition-agent-preparation.ts";
import { verifyDefinitionMaterialsLive, verifyDefinitionMaterialsRecovery } from "./definition-materials-agent-live.ts";

assert.equal(process.env.SDABLE_DEFINITION_CONFIRMATION_NATIVE, "1", "Explicit opt-in required for real Codex and synthetic confirmation");
assert.equal(process.platform, "darwin", "Native Wry acceptance requires macOS");
delete process.env.TAURI_CONFIG;
const root = resolve(import.meta.dirname, "../..");
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "sdable-definition-confirmation-")));
const source = join(temporary, "source");
const cargoTarget = join(temporary, "cargo-target");
const identifier = `com.sdable.desktop.definitionconfirmationtest.${randomUUID().replaceAll("-", "")}`;
assert.match(identifier, /^com\.sdable\.desktop\.definitionconfirmationtest\.[a-f0-9]{32}$/);
assert.ok(!existsSync(join(homedir(), "Library/Application Support", identifier)), "Test profile must be fresh");
let phase = "preflight", executable = "", stoppedCount = 0;
const deliveryOnly = process.env.SDABLE_DEFINITION_DELIVERY_NATIVE === "1";
let owned: ResourceContext | undefined;
let currentNative: { endpoint: string; id: string; pid: number; appData: string } | undefined;
const evidence: Record<string, unknown> = {
  observedAt: new Date().toISOString(), identifier, temporary, cargoTarget,
  boundary: "Synthetic authorized test; unique bundle/AppData, temporary repository, real Wry IPC/DOM and real Codex. Test automation triggers confirmation; this is not the user's Human Definition confirmation, Accept or release.",
  classification: "incomplete",
  unverified: ["Claude Code", "OpenCode", "Cursor", "real Provider truncation", "forced history unavailability", "permission interaction coexistence", "concurrent confirm/edit", "unsent draft across session switch"],
};
function save(name: string, value: unknown) { writeFileSync(join(temporary, name), `${JSON.stringify(value, null, 2)}\n`); }
function setPhase(value: string) { phase = value; writeFileSync(join(temporary, "current-phase.txt"), `${value}\n`); process.stdout.write(`phase=${value}\n`); }
function command(file: string, args: string[], cwd: string) {
  const result = spawnSync(file, args, { cwd, encoding: "utf8", timeout: 30_000, maxBuffer: 32 * 1024 * 1024 });
  assert.equal(result.status, 0, safeText(result.error?.message ?? result.stderr));
  return result.stdout.trim();
}
export async function waitDefinitionNative<T>(label: string, probe: () => Promise<T | undefined>, timeout = 120_000): Promise<T> {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await probe();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: timeout, intervals: [200], message: label }).toBe(true);
  return result;
}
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
async function start(generation: number) {
  const binary = executable, workspace = source;
  setPhase(`native-start-${generation}`);
  const attemptId = `definition-native-${generation}-${randomUUID()}`, instanceKey = `${attemptId}::tauri`;
  owned = prepareResourceFromHost({ runtimeRoot: temporary, workspace, attemptId, serviceId: "tauri", resourceHostPath: binary }).context;
  const endpoint = `http://127.0.0.1:${await port()}`;
  const env: NodeJS.ProcessEnv = {};
  for (const key of ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG", "LC_ALL"]) env[key] = process.env[key];
  env.RUST_MIN_STACK = "16777216";
  env.TAURI_WEBDRIVER_PORT = new URL(endpoint).port;
  const launched = await spawnRegistered(`exec '${binary.replaceAll("'", "'\\''")}'`, {
    cwd: workspace, env, logPath: join(temporary, "attempts", instanceKey, "runtime.log"), resourceContext: owned,
  }, () => {});
  const context = owned;
  const pid = await waitDefinitionNative("owned App PID", async () => {
    for (const member of observeResource(context).members) {
      const result = spawnSync("/bin/ps", ["-ww", "-p", String(member.pid), "-o", "comm="], { encoding: "utf8" });
      if (result.status === 0 && result.stdout.trim() === binary) return member.pid;
    }
    return undefined;
  });
  const id = await waitDefinitionNative("Wry WebDriver", async () => {
    assert.ok(processIdentity(pid), "App exited before Wry became available");
    try { return await session(endpoint); } catch { return undefined; }
  });
  type Identity = { identifier?: string; appData?: string; url: string; readyState: string; hasGlobal: boolean; hasApp: boolean; hasPath: boolean; hasContext: boolean };
  let observedIdentity: Identity | undefined;
  const identity = await (async () => {
    try {
      return await waitDefinitionNative("real WebView identity APIs", async () => {
        observedIdentity = await evaluate<Identity>(endpoint, id, `return {url:location.href,readyState:document.readyState,
          hasGlobal:!!window.__TAURI__,hasApp:typeof window.__TAURI__?.app?.getIdentifier==='function',hasPath:typeof window.__TAURI__?.path?.appDataDir==='function',hasContext:!!window.__TAURI_INTERNALS__,
          identifier:typeof window.__TAURI__?.app?.getIdentifier==='function'?await window.__TAURI__.app.getIdentifier():undefined,
          appData:typeof window.__TAURI__?.path?.appDataDir==='function'?await window.__TAURI__.path.appDataDir():undefined};`);
        return observedIdentity.identifier && observedIdentity.appData ? { ...observedIdentity, identifier: observedIdentity.identifier, appData: observedIdentity.appData } : undefined;
      });
    } finally { save(`startup-readiness-${generation}.json`, { pid, endpoint, lastObservation: observedIdentity ?? null }); }
  })();
  assert.equal(identity.identifier, identifier); assert.equal(identity.url, "tauri://localhost");
  assert.equal(resolve(identity.appData), join(homedir(), "Library/Application Support", identifier));
  await waitPreparation(endpoint, id);
  save(`identity-${generation}.json`, { ...identity, pid, process: processIdentity(pid), launch: launched.record });
  return { endpoint, id, pid, appData: resolve(identity.appData) };
}
async function stop() {
  if (!owned) return;
  assert.equal(stopResource(owned, true), true, "Owned resource cleanup acknowledged");
  const stopped = observeResource(owned);
  assert.equal(stopped.phase, "stopped"); assert.deepEqual(stopped.members, []);
  save(`stopped-${stoppedCount++}-${stopped.generation}.json`, stopped); owned = undefined;
}
async function snapshot(native: { endpoint: string; id: string }, name: string) {
  const pixels = await webdriver<string>(native.endpoint, `/session/${native.id}/screenshot`);
  writeFileSync(join(temporary, `${name}.png`), Buffer.from(pixels, "base64"));
}
process.stdout.write(`SDABLE_DEFINITION_NATIVE_EVIDENCE=${temporary}\n`);
try {
  const disk = statfsSync(temporary);
  assert.ok(disk.bavail * disk.bsize >= 8 * 1024 ** 3, "Isolated native build needs 8 GiB");
  evidence.diskBefore = { availableBytes: disk.bavail * disk.bsize };
  const git = "/Library/Developer/CommandLineTools/usr/bin/git";
  evidence.runnerSources = Object.fromEntries(["verify-definition-confirmation-native.ts", "definition-agent-preparation.ts", "definition-materials-agent-live.ts", "native-packaged-app.ts", "work-round-blocker-agent-live.ts"].map(name => [name, createHash("sha256").update(readFileSync(join(root, "quality/checks", name))).digest("hex")]));
  const untracked = command(git, ["ls-files", "--others", "--exclude-standard", "-z"], root).split("\0").filter(Boolean).sort().map(path => {
    const absolute = join(root, path), symlink = lstatSync(absolute).isSymbolicLink();
    return { path, kind: symlink ? "symlink" : "file", sha256: createHash("sha256").update(symlink ? readlinkSync(absolute) : readFileSync(absolute)).digest("hex") };
  });
  evidence.sourceIdentity = { scope: "HEAD plus tracked diff and listed untracked contents; symlink digest covers link text without reading its target", untracked, revision: command(git, ["rev-parse", "HEAD"], root), status: command(git, ["status", "--short"], root), trackedDiffSha256: createHash("sha256").update(command(git, ["diff", "HEAD"], root)).digest("hex") };
  process.env.CARGO_PROFILE_DEV_DEBUG = "0"; process.env.CARGO_INCREMENTAL = "0";
  executable = await prepareNativePackagedApp({ root, temporary, source, cargoTarget,
    configPath: join(temporary, "tauri.conf.json"), identifier, productName: `Sdable Definition Test ${identifier.slice(-8)}`, phase: setPhase,
    ...(deliveryOnly ? { sourceSetup: (isolated: string) => {
      command(git, ["init", "--initial-branch=main"], isolated);
      command(git, ["fetch", "--no-tags", "--depth=1", root, "HEAD"], isolated);
      command(git, ["reset", "--mixed", "FETCH_HEAD"], isolated);
    } } : {}),
  });
  evidence.artifact = { executable, sha256: createHash("sha256").update(readFileSync(executable)).digest("hex") };
  const first = await start(1); currentNative = first;
  const active = currentNative;
  assert.ok(active, "A current native App must remain active for the independent new-Project path");
  const path = join(temporary, "project"); mkdirSync(path);
  command(git, ["init", "--initial-branch=main"], path);
  writeFileSync(join(path, "README.md"), "Synthetic Definition confirmation acceptance.\n");
  command(git, ["add", "README.md"], path);
  command(git, ["-c", "user.name=Native Acceptance", "-c", "user.email=native-acceptance@example.invalid", "commit", "-m", "Initialize isolated test"], path);
  const project = await invoke<Project>(active.endpoint, active.id, "register_project", { sourcePath: path, consentConfirmed: true });
  await waitPreparation(active.endpoint, active.id, "get_project_preparation", { projectId: project.id });
  assert.ok(realpathSync(project.managementPath).startsWith(`${active.appData}/`));
  evidence.project = project;
  const context = { native: active, project, identifier, temporary, openSpecRuntime: join(dirname(executable), "../Resources/openspec"), phase: setPhase, save, snapshot: (name: string) => snapshot(active, name) };
  if (process.env.SDABLE_WORK_ROUND_BLOCKER_NATIVE === "1") {
    const { verifyWorkRoundBlockerLive } = await import("./work-round-blocker-agent-live.ts");
    evidence.blocker = await verifyWorkRoundBlockerLive(context);
  } else {
    await prepareDefinitionCodex(context);
    const materials = await verifyDefinitionMaterialsLive(context, deliveryOnly);
    evidence.materials = materials;
    if (!deliveryOnly) {
      await stop(); currentNative = undefined;
      const second = await start(2); currentNative = second; assert.equal(second.appData, first.appData); assert.notEqual(second.pid, first.pid);
      evidence.materialsRecovery = await verifyDefinitionMaterialsRecovery({ ...context, native: second }, materials);
    }
  }
  evidence.classification = "verified";
} catch (error) {
  evidence.classification = "failed"; evidence.failure = { phase, message: safeText(error) }; process.exitCode = 1;
  if (currentNative) { try { await snapshot(currentNative, "failure-observed"); } catch (failure) { evidence.failureScreenshot = safeText(failure); } }
} finally {
  try { await stop(); } catch (error) { evidence.cleanupFailure = safeText(error); evidence.classification = "failed"; process.exitCode = 1; }
  save("definition-confirmation-native.json", evidence);
  process.stdout.write(`evidence=${join(temporary, "definition-confirmation-native.json")}\n`);
}
