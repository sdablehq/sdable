#!/usr/bin/env node
import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, statfsSync, writeFileSync } from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { DatabaseSync } from "node:sqlite";
import { homedir, tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { observeResource, processIdentity, spawnRegistered, stopResource } from "@sdable/service-runtime/process-group";
import type { ResourceContext } from "@sdable/service-runtime/resource-types";
import { withCua } from "../../previews/tauri/src/cua-sdk.ts";
import { nativeComputer, NATIVE_DRIVER } from "../../previews/tauri/src/cua-computer.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type { StartupDiagnostic } from "../../apps/desktop/src/types/startup.ts";
import { prepareResourceFromHost } from "../fixtures/native/resource-owner.ts";
import { inspectNativeBundleResources, prepareNativePackagedApp } from "./native-packaged-app.ts";
import { verifyLifecycleGuideAgentLive } from "./lifecycle-guide-agent-live.ts";
import { registerNativePreview, verifyNativeNode } from "./native-resource-receipt.ts";
import { evaluate, reloadNativeDocument, invoke, safeText, session, waitPreparation, webdriver } from "./native-webdriver.ts";

assert.equal(process.env.SDABLE_LIFECYCLE_GUIDE_NATIVE, "1", "Run the opt-in Host-owned native acceptance entry");
verifyNativeNode();
delete process.env.TAURI_CONFIG;
const root = resolve(import.meta.dirname, "../..");
const temporary = realpathSync(mkdtempSync(join(tmpdir(), "sdable-lifecycle-guide-native-")));
const preparedPath = process.env.SDABLE_LIFECYCLE_NATIVE_PREPARED;
const prepared = preparedPath ? JSON.parse(readFileSync(preparedPath, "utf8")) as { identifier: string; temporary: string; cargoTarget: string; executable: string } : undefined;
const profileEvidencePath = process.env.SDABLE_LIFECYCLE_NATIVE_PROFILE_EVIDENCE;
const priorProfile = profileEvidencePath ? JSON.parse(readFileSync(profileEvidencePath, "utf8")) as { identifier: string; executable: string; failure: unknown; executableSha256?: string; preparedArtifact?: { executableSha256: string } } : undefined;
const rebuild = process.env.SDABLE_LIFECYCLE_NATIVE_REBUILD === "1";
assert.ok(!rebuild || prepared, "Rebuild requires an explicit isolated artifact identity");
const source = prepared && !rebuild ? join(realpathSync(prepared.temporary), "source") : join(temporary, "source");
const cargoTarget = resolve(process.env.SDABLE_LIFECYCLE_NATIVE_CARGO_TARGET ?? join(temporary, "cargo-target"));
assert.ok(cargoTarget !== join(root, "target"), "The normal repository target cannot receive native acceptance outputs");
const identifier = prepared?.identifier ?? `com.sdable.desktop.lifecycleguidetest.${randomUUID().replaceAll("-", "")}`;
assert.match(identifier, /^com\.sdable\.desktop\.lifecycleguidetest\.[a-f0-9]{32}$/);
const profileExists = existsSync(join(homedir(), "Library/Application Support", identifier));
if (priorProfile) {
  assert.ok(prepared && profileExists, "Profile reuse requires explicit prepared artifact and existing owned profile evidence");
  assert.equal(priorProfile.identifier, identifier);
} else {
  assert.ok(!profileExists, "An existing profile requires explicit evidence from this isolated acceptance");
}
const productName = `Sdable Lifecycle Guide ${identifier.slice(-8)}`;
const evidencePath = join(temporary, "lifecycle-guide-native.json");
const evidence: Record<string, unknown> = {
  observedAt: new Date().toISOString(), identifier, temporary, cargoTarget,
  boundary: `${priorProfile ? "previously verified synthetic profile" : "fresh isolated profile"}, isolated packaged App, real Wry IPC/DOM, two owned process generations with the same AppData; real Guide Agent is independently classified`,
  limits: ["No update installation was attempted", "Count-only IPC observation starts before project entry, not before WebView bootstrap"],
};
if (priorProfile) evidence.existingOwnedProfile = { manifest: realpathSync(profileEvidencePath!), previousFailure: priorProfile.failure,
  previousIdentity: JSON.parse(readFileSync(join(resolve(profileEvidencePath!, ".."), "identity-1.json"), "utf8")) };
let phase = "prepare", executable = "";
let owned: ResourceContext | undefined;
type Native = { endpoint: string; id: string; pid: number; appData: string; generation: number };
type RawResult = { admitted: true; value: unknown } | { admitted: false; error: unknown };
type Guide = { id: string; projectId: string; title: string; status: string; revision: number };
type LogBatch = { source: string; cursor: unknown; content: string; hasMore: boolean; error: string | null };
type LogRecord = { kind?: string; diagnosticRun?: string; processId?: number; code?: number; data?: { errorId?: string } };
function save(name: string, value: unknown) { writeFileSync(join(temporary, name), `${JSON.stringify(value, null, 2)}\n`); }
function setPhase(value: string) {
  phase = value;
  writeFileSync(join(temporary, "current-phase.txt"), `${phase}\n`);
}
function command(command: string, args: string[], cwd: string) {
  const result = spawnSync(command, args, { cwd, encoding: "utf8", timeout: 30_000 });
  assert.equal(result.status, 0, `${command}: ${result.error?.message ?? result.stderr}`);
}
function shellQuote(value: string) { return `'${value.replaceAll("'", "'\\''")}'`; }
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
async function waitFor<T>(label: string, probe: () => Promise<T | undefined>, timeout = 120_000): Promise<T> {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await probe();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: timeout, intervals: [150], message: label }).toBe(true);
  return result;
}
async function start(generation: number): Promise<Native> {
  setPhase(`start-${generation}`);
  const attemptId = `lifecycle-native-${generation}-${randomUUID()}`;
  const instanceKey = `${attemptId}::tauri`;
  owned = prepareResourceFromHost({ runtimeRoot: temporary, workspace: source, attemptId, serviceId: "tauri", resourceHostPath: executable }).context;
  registerNativePreview({ runtimeRoot: temporary, instanceKey, resourceContext: owned });
  const assigned = await port();
  const endpoint = `http://127.0.0.1:${assigned}`;
  const environment: NodeJS.ProcessEnv = {};
  for (const key of ["PATH", "HOME", "USER", "LOGNAME", "SHELL", "TMPDIR", "LANG", "LC_ALL"]) environment[key] = process.env[key];
  environment.TAURI_WEBDRIVER_PORT = String(assigned);
  const launched = await spawnRegistered(`exec ${shellQuote(executable)}`, {
    cwd: source, env: environment, logPath: join(temporary, "attempts", instanceKey, "runtime.log"), resourceContext: owned,
  }, () => {});
  const context = owned;
  const pid = await waitFor("owned packaged App PID", async () => {
    const owner = observeResource(context);
    for (const member of owner.members) {
      const observation = spawnSync("/bin/ps", ["-ww", "-p", String(member.pid), "-o", "comm="], { encoding: "utf8" });
      if (observation.status === 0 && observation.stdout.trim() === executable) return member.pid;
    }
    return undefined;
  });
  const id = await waitFor("native WebDriver", async () => {
    assert.ok(processIdentity(pid), "Owned App ended before WebDriver became available");
    try { return await session(endpoint); } catch { return undefined; }
  });
  const identity = await waitFor("real WebView identity", async () => {
    const value = await evaluate<{ identifier?: string; appData?: string; url: string }>(endpoint, id, `
      return {url:location.href, identifier:typeof window.__TAURI__?.app?.getIdentifier === 'function' ? await window.__TAURI__.app.getIdentifier() : undefined,
        appData:typeof window.__TAURI__?.path?.appDataDir === 'function' ? await window.__TAURI__.path.appDataDir() : undefined};`);
    return value.identifier && value.appData ? value : undefined;
  });
  assert.equal(identity.identifier, identifier);
  assert.equal(identity.url, "tauri://localhost");
  assert.ok(identity.appData!.replace(/\/$/, "").endsWith(`/${identifier}`));
  assert.ok(!identity.appData!.includes("/com.sdable.desktop/"));
  await waitPreparation(endpoint, id);
  save(`identity-${generation}.json`, { ...identity, pid, process: processIdentity(pid), launch: launched.record });
  return { endpoint, id, pid, appData: identity.appData!.replace(/\/$/, ""), generation };
}
async function raw(native: Native, name: string, args: Record<string, unknown> = {}): Promise<RawResult> {
  return evaluate<RawResult>(native.endpoint, native.id, `
    try { return {admitted:true,value:await window.__TAURI_INTERNALS__.invoke(arguments[0],arguments[1])}; }
    catch(error) { return {admitted:false,error}; }`, [name, args]);
}
async function log(native: Native) {
  let content = "", cursor: unknown = null;
  for (let page = 0; page < 32; page++) {
    const batch = await invoke<LogBatch>(native.endpoint, native.id, "read_host_diagnostics", { cursor });
    assert.equal(batch.source, "hostDiagnostics"); assert.equal(batch.error, null);
    content += batch.content;
    if (!batch.hasMore) return { content, records: content.split("\n").filter(Boolean).map(line => JSON.parse(line) as LogRecord) };
    cursor = batch.cursor;
  }
  throw new Error("Historical diagnostic read exceeded bounded pages");
}
function guideBytes(project: Project) {
  const path = join(project.managementPath, "data/project.sqlite3");
  const database = new DatabaseSync(path, { readOnly: true });
  try {
    const row = database.prepare("SELECT envelope, checksum FROM configuration_values WHERE kind = 'project.guides'").get();
    assert.ok(row?.envelope instanceof Uint8Array && typeof row.checksum === "string", "Persisted Guide owner envelope exists");
    return { path, sha256: createHash("sha256").update(row.envelope).digest("hex"), checksum: row.checksum };
  } finally { database.close(); }
}
async function snapshot(native: Native, name: string) {
  const image = await webdriver<string>(native.endpoint, `/session/${native.id}/screenshot`);
  writeFileSync(join(temporary, `${name}.png`), Buffer.from(image, "base64"));
}
async function ui(native: Native, project: Project, generation: number) {
  setPhase(`actual-project-ui-${generation}`);
  await invoke(native.endpoint, native.id, "set_global_setup_guide_completed", { completed: true });
  await reloadNativeDocument(native.endpoint, native.id);
  await waitFor("project library", async () => await evaluate<boolean>(native.endpoint, native.id,
    `return [...document.querySelectorAll('.project-item')].some(node => node.querySelector('small')?.textContent === arguments[0]);`, [project.sourcePath]) ? true : undefined);
  await evaluate(native.endpoint, native.id, `
    const original = window.__TAURI_INTERNALS__.invoke;
    window.__sdableNativeAudit = {enabled:true,calls:[]};
    window.__TAURI_INTERNALS__.invoke = function(command, args, options) {
      if (window.__sdableNativeAudit.enabled) window.__sdableNativeAudit.calls.push(command);
      return original.call(this,command,args,options);
    };
    [...document.querySelectorAll('.project-item')].find(node => node.querySelector('small')?.textContent === arguments[0]).click();
    return true;`, [project.sourcePath]);
  await waitFor("workspace main navigation", async () => await evaluate<boolean>(native.endpoint, native.id,
    `return document.querySelector('.projects-shell--workspace') !== null && document.querySelector('.project-item') === null;`) ? true : undefined);
  await new Promise(done => setTimeout(done, 500));
  const entry = await evaluate<{ setup: number; guide: number; buttons: string[]; calls: string[] }>(native.endpoint, native.id, `
    return {setup:document.querySelectorAll('.setup-guide,.first-use-guide').length,
      guide:document.querySelectorAll('.project-guide-panel,.guide-review-list').length,
      buttons:[...document.querySelectorAll('button')].map(node => node.textContent?.trim() ?? ''), calls:window.__sdableNativeAudit.calls};`);
  assert.equal(entry.setup, 0); assert.equal(entry.guide, 0);
  assert.ok(!entry.buttons.some(text => /场景指引|Scenario Reachability|Scenario Guides|配置向导|Setup Guide/i.test(text)));
  await snapshot(native, `project-${generation}`);
  const clickedSettings = await evaluate<boolean>(native.endpoint, native.id, `
    const button=[...document.querySelectorAll('button')].find(node => /^(设置|Settings)$/.test(node.textContent?.trim() ?? '') || /^(设置|Settings)$/.test(node.getAttribute('aria-label') ?? ''));
    if(!button)return false;button.click();return true;`);
  assert.equal(clickedSettings, true, "Real Settings entry remains reachable");
  await waitFor("actual Settings", async () => await evaluate<boolean>(native.endpoint, native.id, "return document.querySelector('.settings-surface') !== null;") ? true : undefined);
  const aboutClicked = await evaluate<boolean>(native.endpoint, native.id, `
    const button=[...document.querySelectorAll('.settings-frame__tabs button')].find(node => /^(关于|About)$/.test(node.textContent?.trim() ?? ''));
    if(!button)return false;button.click();return true;`);
  assert.equal(aboutClicked, true, "About must be reachable from the Settings directory");
  const version = await invoke<string>(native.endpoint, native.id, "plugin:app|version");
  await waitFor("actual About version", async () => await evaluate<boolean>(native.endpoint, native.id,
    "return document.querySelector('.settings-frame__pane')?.textContent?.includes(arguments[0]) === true;", [version]) ? true : undefined);
  const about = await evaluate<{ text: string; buttons: string[]; calls: string[]; setup: number }>(native.endpoint, native.id, `
    window.__sdableNativeAudit.enabled=false;
    return {text:document.querySelector('.settings-frame__pane')?.textContent ?? '',buttons:[...document.querySelectorAll('.settings-frame__tabs button, .settings-surface button')].map(node => node.textContent?.trim() ?? ''),
      calls:window.__sdableNativeAudit.calls,setup:document.querySelectorAll('.setup-guide,.first-use-guide').length};`);
  assert.equal(about.setup, 0);
  assert.ok(!about.buttons.some(text => /向导|Guide/i.test(text)));
  const forbidden = ["list_guide", "list_project_scenario_guides", "get_setup_guide_state", "get_global_setup_guide_completed", "set_global_setup_guide_completed"];
  assert.deepEqual(about.calls.filter(name => forbidden.includes(name)), [], "Hidden product Guides must not issue native calls during entry and Settings/About navigation");
  await snapshot(native, `about-${generation}`);
  save(`ui-${generation}.json`, { entry, about, version, observation: "count-only wrapper forwards every actual IPC unchanged" });
  return { version, guideReadCalls: 0, setupDialogs: 0 };
}
async function stop(native?: Native) {
  if (!owned) return;
  setPhase(`owned-stop-${native?.generation ?? "failed"}`);
  assert.equal(stopResource(owned, true), true, "Existing resource owner must confirm process cleanup");
  const stopped = observeResource(owned);
  assert.equal(stopped.phase, "stopped"); assert.deepEqual(stopped.members, []);
  if (native) assert.equal(processIdentity(native.pid), null, "Actual App PID must have ended");
  save(`stopped-${native?.generation ?? "failed"}.json`, stopped);
  owned = undefined;
}
process.stdout.write(`SDABLE_NATIVE_TEMPORARY=${temporary}\n`);
try {
  const disk = statfsSync(temporary);
  assert.ok(disk.bavail * disk.bsize >= 8 * 1024 ** 3, "Isolated native build needs 8 GiB available without cleanup");
  evidence.diskBefore = { availableBytes: disk.bavail * disk.bsize };
  process.env.CARGO_PROFILE_DEV_DEBUG = "0"; process.env.CARGO_PROFILE_TEST_DEBUG = "0"; process.env.CARGO_INCREMENTAL = "0";
  if (prepared && !rebuild) {
    setPhase("prepared-native-resources");
    assert.equal(realpathSync(prepared.cargoTarget), realpathSync(cargoTarget));
    executable = realpathSync(prepared.executable);
    assert.ok(executable.startsWith(`${realpathSync(cargoTarget)}/debug/bundle/macos/`), "Prepared App must remain inside the owned native target");
    inspectNativeBundleResources(executable, temporary);
    if (priorProfile) {
      assert.equal(realpathSync(priorProfile.executable), executable);
      assert.equal(createHash("sha256").update(readFileSync(executable)).digest("hex"), priorProfile.executableSha256 ?? priorProfile.preparedArtifact?.executableSha256);
    }
    evidence.preparedArtifact = { manifest: realpathSync(preparedPath!), source, identifier, executableSha256: createHash("sha256").update(readFileSync(executable)).digest("hex"), frozenBundleConfiguration: JSON.parse(readFileSync(join(prepared.temporary, "tauri.conf.json"), "utf8")) };
  } else {
    executable = await prepareNativePackagedApp({ root, temporary, source, cargoTarget, configPath: join(temporary, "tauri.conf.json"), identifier, productName, phase: setPhase });
  }
  evidence.executable = executable;
  evidence.executableSha256 = createHash("sha256").update(readFileSync(executable)).digest("hex");
  if (!prepared || rebuild) {
    const revision = spawnSync("git", ["rev-parse", "HEAD"], { cwd: root, encoding: "utf8" });
    assert.equal(revision.status, 0);
    evidence.buildSource = { source, repositoryRevision: revision.stdout.trim(), rebuiltOwnedIdentifier: rebuild, priorExecutableSha256: priorProfile?.executableSha256 ?? priorProfile?.preparedArtifact?.executableSha256,
      diagnosticOwnerSha256: createHash("sha256").update(readFileSync(join(source, "apps/desktop/host/src/runtime_log/host_diagnostics/view.rs"))).digest("hex") };
  }
  const first = await start(1);
  const projects: Project[] = [];
  for (const label of ["one", "two"]) {
    const path = join(temporary, `project-${label}`); mkdirSync(path);
    command("git", ["init", "--initial-branch=main"], path);
    writeFileSync(join(path, "README.md"), `Native lifecycle/Guide acceptance ${label}\n`);
    command("git", ["add", "README.md"], path);
    command("git", ["-c", "user.name=Native Acceptance", "-c", "user.email=native-acceptance@example.invalid", "commit", "-m", "Initialize isolated acceptance project"], path);
    const project = await invoke<Project>(first.endpoint, first.id, "register_project", { sourcePath: path, consentConfirmed: true });
    await waitPreparation(first.endpoint, first.id, "get_project_preparation", { projectId: project.id });
    projects.push(project);
    await invoke(first.endpoint, first.id, "create_guide", { projectId: project.id, changeId: null, requirementId: null, source: "humanGuided", title: `Acceptance Guide ${label}`, body: `Only project ${label}` });
  }
  const before = projects.map(guideBytes);
  const reads = [];
  for (const [index, project] of projects.entries()) {
    const records = await invoke<Guide[]>(first.endpoint, first.id, "list_project_scenario_guides", { projectId: project.id });
    assert.equal(records.length, 1); assert.equal(records[0]!.projectId, project.id); assert.equal(records[0]!.status, "accepted");
    assert.equal(records[0]!.title, `Acceptance Guide ${index === 0 ? "one" : "two"}`);
    reads.push(records);
  }
  const obsolete = await raw(first, "list_guide", { projectId: projects[0]!.id });
  assert.equal(obsolete.admitted, false, "Old command dispatcher must not execute");
  assert.deepEqual(projects.map(guideBytes), before, "New read and old unknown-command rejection must not alter Guide bytes");
  save("guide-read-dispatcher.json", { projects, reads, before, after: projects.map(guideBytes), obsolete });
  evidence.guideDispatcher = { projectCount: 2, scopePreserved: true, durableGuideBytesUnchanged: true, oldCommandRejected: true };
  evidence.firstUI = await ui(first, projects[0]!, 1);
  setPhase("real-history-read-failure");
  const invalidRead = await raw(first, "read_host_diagnostics", { cursor: { generation: "native-invalid-anchor", offset: 0, anchor: Array(33).fill(0) } });
  assert.equal(invalidRead.admitted, false, "Invalid cursor must reject through real native IPC");
  const readFault = invalidRead.admitted ? undefined : invalidRead.error as { code?: number; data?: { errorId?: string } };
  assert.equal(readFault?.code, 90809); assert.ok(readFault.data?.errorId);
  const recoveredRead = await log(first);
  save("history-read-observation.json", { invalidRead, recoveredRead });
  const readOccurrence = recoveredRead.records.find(record => record.data?.errorId === readFault.data!.errorId);
  assert.ok(readOccurrence, "Native rejection must retain its original identity in Host diagnostics");
  assert.equal(readOccurrence.code, 90809); assert.equal(readOccurrence.processId, first.pid);
  save("history-read-failure.json", { invalidRead, readOccurrence });
  evidence.historyReadFailure = { code: 90809, errorId: readFault.data!.errorId, explicitReadRecovered: true, sameLoggedIdentity: true };
  const fault = readFault;
  const old = readOccurrence;
  save("first-failure.json", { failed: invalidRead, old });
  writeFileSync(join(temporary, "history-first.log"), recoveredRead.content);
  evidence.first = { pid: first.pid, appData: first.appData, errorId: fault.data!.errorId, diagnosticRun: old.diagnosticRun };
  const nativeSocket = process.env.SDABLE_NATIVE_CUA_SOCKET;
  try {
    const windowTitle = await evaluate<string>(first.endpoint, first.id, "return await window.__TAURI__.window.getCurrentWindow().title();");
    await withCua(nativeSocket, async call => {
      const observed = await nativeComputer({ action: "screenshot", outputPath: join(temporary, "quit-before.png"), mainWindowOnly: true },
        { nativeDriver: NATIVE_DRIVER, pid: first.pid, windowTitle }, call);
      assert.equal(observed.pid, first.pid);
      save("quit-window-observation.json", { windowTitle, ...observed });
      return call("press_key", { pid: first.pid, window_id: observed.windowId, key: "cmd+q", delivery_mode: "foreground" });
    });
    const ended = await waitFor("native quit completion", async () => processIdentity(first.pid) ? undefined : true, 15_000);
    evidence.normalQuitObserved = ended;
  } catch (error) {
    evidence.normalQuit = { status: "unverified", reason: safeText(error) };
  }
  await stop(first);
  const second = await start(2);
  assert.equal(second.appData, first.appData); assert.notEqual(second.pid, first.pid);
  const current = await invoke<StartupDiagnostic[]>(second.endpoint, second.id, "get_startup_diagnostics");
  assert.ok(!current.some(item => item.id === fault.data!.errorId || (item.data as { errorId?: string })?.errorId === fault.data!.errorId));
  const historical = await log(second);
  const retained = historical.records.find(record => record.data?.errorId === fault.data!.errorId);
  assert.deepEqual(retained, old, "Historical occurrence must remain unchanged across the two actual processes");
  const notifications = await evaluate<{ toastCount: number; toastText: string[]; libraryText: string }>(second.endpoint, second.id, `
    return {toastCount:document.querySelectorAll('.error-notification').length,toastText:[...document.querySelectorAll('.error-notification')].map(node => node.textContent ?? ''),libraryText:document.querySelector('.project-library')?.textContent ?? ''};`);
  assert.equal(notifications.toastCount, 0, "Restart must not notify old process faults");
  save("second-diagnostic-scope.json", { current, retained, notifications });
  writeFileSync(join(temporary, "history-second.log"), historical.content);
  evidence.second = { pid: second.pid, appData: second.appData, historicalOccurrenceUnchanged: true, currentSnapshotExcludesPriorFailure: true, oldToastCount: notifications.toastCount };
  evidence.secondUI = await ui(second, projects[1]!, 2);
  assert.deepEqual(projects.map(guideBytes), before, "UI navigation must preserve hidden Guide data");
  evidence.lifecycleClosing = { status: "unverified", reason: "Existing idle App control does not provide a stable cancellable closing interval; no new work or test-only control was added to manufacture one" };
  evidence.nativeAppStatus = "verified";
  setPhase("real-guide-agent");
  try {
    evidence.guideAgent = await verifyLifecycleGuideAgentLive({ native: second, identifier, project: projects[1]!, temporary, onPhase: setPhase });
    save("guide-agent-live.json", evidence.guideAgent);
  } catch (error) {
    evidence.guideAgent = { classification: "failed", phase, message: safeText(error) };
    save("guide-agent-live.json", evidence.guideAgent);
    throw error;
  }
  await stop(second);
  evidence.status = "passed-with-unverified-lifecycle-closing";
  setPhase("passed");
} catch (error) {
  evidence.status = "failed"; evidence.failure = { phase, message: safeText(error) };
  save("failure.json", evidence.failure);
  process.stderr.write(`SDABLE_NATIVE_PHASE=${phase}\nSDABLE_NATIVE_REASON=${safeText(error)}\n`);
  throw error;
} finally {
  if (owned) {
    try { await stop(); } catch (error) { evidence.cleanupFailure = safeText(error); }
  }
  save("lifecycle-guide-native.json", evidence);
  process.stdout.write(`SDABLE_NATIVE_EVIDENCE=${evidencePath}\n`);
}
