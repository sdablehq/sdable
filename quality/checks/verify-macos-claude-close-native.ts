import { once } from "node:events";
import { expect as playwrightExpect } from "@playwright/test";
import assert from "node:assert/strict";
import { spawn, spawnSync, type ChildProcess } from "node:child_process";
import { createHash, randomUUID } from "node:crypto";
import {
  closeSync, cpSync, existsSync, lstatSync, mkdirSync, openSync, readFileSync,
  readdirSync, readlinkSync, realpathSync, writeFileSync,
} from "node:fs";
import { createServer, type AddressInfo } from "node:net";
import { homedir } from "node:os";
import { basename, dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import type { IntentProjection } from "../../apps/desktop/src/types/agentIntent.ts";
import type { Project } from "../../apps/desktop/src/types/project.ts";
import type {
  AgentAuthenticationOptionStatus, AgentConnectorStatus, AgentMetadataCache,
  AgentSession, AgentTurnResult,
} from "../../apps/desktop/src/types/session.ts";
import { evaluate, invoke, safeText, session, waitPreparation } from "./native-webdriver.ts";

const root = realpathSync(resolve(import.meta.dirname, "../.."));
const reply = "SDABLE_CLAUDE_CLOSE_NATIVE_OK";
type Generation = "first" | "restart";
type Exit = { code: number | null; signal: NodeJS.Signals | null; launchError: string | null };
type Native = {
  generation: Generation; child: ChildProcess; pid: number; started: string;
  endpoint: string; id: string; title: string; ended: Exit | undefined; exit: Promise<Exit>;
};

function required(name: string) {
  const value = process.env[name];
  assert.ok(value && value.trim() === value, `${name} must be supplied explicitly`);
  return value;
}
function absolute(name: string) {
  const value = required(name);
  assert.ok(isAbsolute(value), `${name} must be absolute`);
  return resolve(value);
}
function digest(value: string | Uint8Array) {
  return createHash("sha256").update(value).digest("hex");
}
function command(file: string, args: string[], cwd: string) {
  const result = spawnSync(file, args, { cwd, encoding: "utf8", timeout: 30_000 });
  assert.equal(result.status, 0, `${file}: ${safeText(result.error?.message ?? result.stderr)}`);
  return result.stdout.trim();
}
function appEnvironment(port: number) {
  const environment = { ...process.env };
  for (const key of Object.keys(environment)) {
    if (key.startsWith("SDABLE_") || key.startsWith("CUA_DRIVER_") ||
        key === "TAURI_CONFIG" || key === "TAURI_WEBDRIVER_PORT" || key.startsWith("VITE_")) {
      delete environment[key];
    }
  }
  environment.TAURI_WEBDRIVER_PORT = String(port);
  return environment;
}
async function freePort() {
  const server = createServer();
  try {
    server.listen(0, "127.0.0.1");
    await once(server, "listening");
    return (server.address() as AddressInfo).port;
  } finally {
    await server[Symbol.asyncDispose]();
  }
}
async function waitFor<T>(label: string, probe: () => Promise<T | undefined>, timeout = 120_000) {
  let result!: T;
  await playwrightExpect.poll(async () => {
    const value = await probe();
    if (value === undefined) return false;
    result = value;
    return true;
  }, { timeout: timeout, intervals: [200], message: label }).toBe(true);
  return result;
}
function sourceSnapshot(directory: string): Record<string, string> {
  const files: Record<string, string> = {};
  const visit = (current: string) => {
    for (const name of readdirSync(current).sort()) {
      if (current === directory && name === ".git") continue;
      const path = join(current, name), key = relative(directory, path), stat = lstatSync(path);
      if (stat.isSymbolicLink()) files[key] = `symlink:${digest(readlinkSync(path))}`;
      else if (stat.isDirectory()) { files[key] = "directory"; visit(path); }
      else { assert.ok(stat.isFile(), "Unexpected non-file in isolated project"); files[key] = digest(readFileSync(path)); }
    }
  };
  visit(directory);
  return files;
}

async function main() {
  assert.equal(process.platform, "darwin", "This acceptance requires macOS");
  assert.equal(required("SDABLE_CLAUDE_CLOSE_NATIVE"), "1");
  const executable = realpathSync(absolute("SDABLE_CLAUDE_CLOSE_NATIVE_EXECUTABLE"));
  const identifier = required("SDABLE_CLAUDE_CLOSE_NATIVE_IDENTIFIER");
  assert.match(identifier, /^com\.sdable\.desktop\.claudeclosetest\.[a-f0-9]{32}$/);
  const evidence = absolute("SDABLE_CLAUDE_CLOSE_NATIVE_EVIDENCE_DIR");
  const runtime = realpathSync(join(root, ".runtime"));
  assert.ok(evidence.startsWith(join(root, ".runtime") + sep), "Evidence must be under this Workspace .runtime");
  assert.ok(!existsSync(evidence), "Use a new evidence directory for each invocation");
  mkdirSync(dirname(evidence), { recursive: true });
  assert.ok(realpathSync(dirname(evidence)) === runtime || realpathSync(dirname(evidence)).startsWith(runtime + sep),
    "Evidence parent must remain inside Workspace .runtime");
  const connector = realpathSync(absolute("SDABLE_CLAUDE_CLOSE_NATIVE_CONNECTOR_DIR"));
  assert.ok(lstatSync(connector).isDirectory(), "Connector source must be the complete installation directory");
  assert.equal(basename(dirname(executable)), "MacOS");
  const contents = dirname(dirname(executable));
  assert.equal(basename(contents), "Contents");
  assert.ok(dirname(contents).endsWith(".app"));
  const plist = join(contents, "Info.plist");
  assert.equal(command("/usr/bin/plutil", ["-extract", "CFBundleIdentifier", "raw", "-o", "-", plist], root), identifier,
    "Prepared bundle identifier must match before creating its profile or launching it");
  assert.equal(command("/usr/bin/plutil", ["-extract", "CFBundleExecutable", "raw", "-o", "-", plist], root), basename(executable));
  const profile = join(homedir(), "Library/Application Support", identifier);
  assert.ok(!existsSync(profile), "Refuse an existing profile, including any running App profile");
  mkdirSync(evidence);
  const save = (name: string, value: unknown) => writeFileSync(join(evidence, name), JSON.stringify(value, null, 2) + "\n");
  let phase = "preflight", current: Native | undefined;
  const summary: Record<string, unknown> = {
    identifier, executableSha256: digest(readFileSync(executable)), observedAt: new Date().toISOString(),
    limitations: [
      "外部操作者负责精确定位隔离 App 并发送真实 Cmd+Q；脚本仅观察退出结果。",
      "真实账户沿用当前用户原生认证；未复制凭据或伪造认证结果。",
      "未逐项读取私有 owner 的 Child、资源和 reader；未证明任意 Provider 后代零残留。",
      "未证明本次恰好出现有效用户变化的子进程、系统读取失败及显式重试。",
      "失败时 IPC 诊断只保存单页脱敏快照；完整进程输出保留在本次本地日志。",
    ],
  };
  const stage = (next: string, extra: Record<string, unknown> = {}) => {
    phase = next;
    const record = { phase, identifier, ...extra };
    save("phase.json", record);
    process.stdout.write(`SDABLE_CLAUDE_CLOSE_NATIVE_PHASE=${phase}\n${JSON.stringify(record)}\n`);
  };
  const call = <T>(native: Native, name: string, args: Record<string, unknown> = {}, timeout = 30_000) =>
    invoke<T>(native.endpoint, native.id, name, args, timeout);
  const alive = (native: Native) => assert.equal(native.ended, undefined, "Owned App exited before this observation");
  async function start(generation: Generation) {
    stage(`starting-${generation}`);
    const port = await freePort();
    const stdout = openSync(join(evidence, `${generation}-stdout.log`), "wx");
    const stderr = openSync(join(evidence, `${generation}-stderr.log`), "wx");
    let child: ChildProcess;
    try { child = spawn(executable, [], { cwd: evidence, env: appEnvironment(port), stdio: ["ignore", stdout, stderr] }); }
    finally { closeSync(stdout); closeSync(stderr); }
    let settleExit!: (result: Exit) => void;
    const exit = new Promise<Exit>(accept => { settleExit = accept; });
    const native: Native = {
      generation, child, pid: child.pid ?? 0, started: "", endpoint: `http://127.0.0.1:${port}`,
      id: "", title: "", ended: undefined, exit,
    };
    current = native;
    let launchError: string | null = null;
    child.once("error", error => { launchError = safeText(error.message); });
    child.once("close", (code, signal) => {
      native.ended = { code, signal, launchError };
      save(`${generation}-exit.json`, { pid: native.pid, started: native.started, ...native.ended });
      settleExit(native.ended);
    });
    assert.ok(native.pid > 0, "Prepared App did not receive a PID");
    native.started = command("/bin/ps", ["-p", String(native.pid), "-o", "lstart="], root);
    assert.ok(native.started, "Actual process creation observation is required");
    native.id = await waitFor("isolated WebDriver", async () => {
      alive(native);
      try { return await session(native.endpoint); } catch { return undefined; }
    });
    const identity = await evaluate<{ identifier: string; appData: string; url: string; title: string }>(native.endpoint, native.id,
      "return {identifier:await window.__TAURI__.app.getIdentifier(),appData:await window.__TAURI__.path.appDataDir(),url:location.href,title:await window.__TAURI__.window.getCurrentWindow().title()};");
    assert.equal(identity.identifier, identifier);
    assert.equal(realpathSync(identity.appData), realpathSync(profile));
    const url = new URL(identity.url);
    assert.equal(url.protocol, "tauri:"); assert.equal(url.hostname, "localhost"); assert.equal(url.search, "");
    native.title = identity.title;
    save(`${generation}-identity.json`, { ...identity, pid: native.pid, started: native.started, executable });
    await waitPreparation(native.endpoint, native.id);
    return native;
  }
  async function observeClaude(native: Native, configure: boolean) {
    stage(`claude-discovery-${native.generation}`);
    if (configure) {
      await call(native, "use_system_agent_executable", { adapter: "claude" });
      await call(native, "set_agent_authentication_selection", { adapter: "claude", authenticationId: "account" });
    }
    const authentication = await call<AgentAuthenticationOptionStatus>(native, "refresh_agent_account_authentication", { adapter: "claude" }, 120_000);
    save(`${native.generation}-authentication.json`, { authenticationId: authentication.authenticationId, state: authentication.state });
    assert.equal(authentication.authenticationId, "account"); assert.equal(authentication.state, "ready");
    const installed = await call<AgentConnectorStatus>(native, "get_agent_connector_status", { adapter: "claude" });
    save(`${native.generation}-connector.json`, { adapter: installed.adapter, state: installed.state, version: installed.version });
    assert.equal(installed.state, "ready", "Production must verify the copied Connector");
    assert.equal(await call(native, "prepare_agent_target", { adapter: "claude" }, 120_000), "connected");
    await call(native, "refresh_agent_models", { adapter: "claude" }, 120_000);
    const catalog = await waitFor("real Claude model discovery", async () => {
      alive(native);
      const catalog = await call<AgentMetadataCache>(native, "get_agent_catalog");
      const discovery = catalog.modelDiscovery?.claude;
      if (discovery?.state === "failed") throw new Error(`Claude discovery failed: ${safeText(discovery.detail)}`);
      return discovery?.state === "ready" && catalog.entries.claude?.models.length ? catalog : undefined;
    });
    const entry = catalog.entries.claude;
    assert.ok(entry); assert.equal(catalog.connectionStates?.claude, "connected");
    const model = entry.models.find(item => item.isDefault) ?? entry.models[0];
    assert.ok(model);
    save(`${native.generation}-discovery.json`, { version: entry.version, runtimeFingerprint: entry.runtimeFingerprint,
      modelCount: entry.models.length, model: model.id, connection: catalog.connectionStates?.claude, state: catalog.modelDiscovery?.claude?.state });
    return model;
  }
  async function diagnostics(native: Native) {
    if (!native.id || native.ended) return;
    for (const name of ["get_app_exit_request", "read_host_diagnostics"]) {
      try {
        const value = await call(native, name, name === "read_host_diagnostics" ? { cursor: null } : {}, 3_000);
        save(`${native.generation}-${name}.json`, JSON.parse(JSON.stringify(value, (_key, item: unknown) => typeof item === "string" ? safeText(item) : item)));
      } catch (error) { save(`${native.generation}-${name}.json`, { error: safeText(error) }); }
    }
  }
  async function waitForCmdQ(native: Native) {
    alive(native);
    stage(`awaiting-cmd-q-${native.generation}`, { pid: native.pid, started: native.started, title: native.title, endpoint: native.endpoint, waitSeconds: 180 });
    let result!: Awaited<typeof native.exit>;
    await playwrightExpect.poll(async () => {
      result = await native.exit;
      return true;
    }, { timeout: 180_000, message: "No normal App exit observed within 180 seconds" }).toBe(true);
    assert.equal(result.launchError, null); assert.equal(result.signal, null); assert.equal(result.code, 0);
    current = undefined;
  }
  try {
    stage("copy-verified-connector-material");
    const destination = join(profile, "agent-connectors", "claude");
    mkdirSync(dirname(destination), { recursive: true });
    const artifact = digest(readFileSync(join(connector, "artifact.json")));
    cpSync(connector, destination, { recursive: true, dereference: true, errorOnExist: true, force: false });
    assert.equal(digest(readFileSync(join(destination, "artifact.json"))), artifact);
    assert.equal(digest(readFileSync(join(connector, "artifact.json"))), artifact, "Source publication changed during copy");
    save("connector-copy.json", { source: connector, destination, artifactSha256: artifact, authority: "production get_agent_connector_status decides readiness" });
    const first = await start("first");
    assert.deepEqual(await call(first, "list_projects"), [], "Fresh profile must have no prior business projects");
    const model = await observeClaude(first, true);
    assert.deepEqual(await call(first, "list_projects"), [], "Discovery must not create a business project");
    const intents = await call<IntentProjection>(first, "get_agent_intents");
    await call(first, "save_agent_intents", {
      expectedRevision: intents.configuration.revision,
      configuration: { defaultSelections: [{
        agent: "claude", model: model.id,
        reasoningEffort: model.defaultReasoningEffort ?? null, serviceTier: null, managedExecutionPermission: "requestApproval",
      }], intents: {}, subagentModelPreference: "balanced" },
    });
    const projectPath = join(evidence, "project"); mkdirSync(projectPath);
    command("git", ["init", "--initial-branch=main"], projectPath);
    command("git", ["-c", "user.name=Sdable Native Verification", "-c", "user.email=native-verification@example.invalid", "commit", "--allow-empty", "-m", "初始化隔离原生验证项目"], projectPath);
    const project = await call<Project>(first, "register_project", { sourcePath: projectPath, consentConfirmed: true });
    assert.equal(realpathSync(project.sourcePath), realpathSync(projectPath));
    assert.ok(realpathSync(project.managementPath).startsWith(realpathSync(profile) + sep));
    await waitPreparation(first.endpoint, first.id, "get_project_preparation", { projectId: project.id });
    assert.deepEqual(await call(first, "list_agent_sessions", { projectId: project.id }), []);
    const before = { head: command("git", ["rev-parse", "HEAD"], projectPath),
      status: command("git", ["status", "--porcelain=v1", "--untracked-files=all"], projectPath), files: sourceSnapshot(projectPath) };
    stage("claude-read-only-turn", { pid: first.pid });
    const turn = await call<AgentTurnResult>(first, "start_and_send_agent_message", {
      projectId: project.id, sessionSpace: "changes", subject: null, contextChangeIds: [], trigger: "projectAssistant",
      adapter: "claude", model: model.id, reasoningEffort: model.defaultReasoningEffort ?? null, serviceTier: null,
      content: `不要调用工具，不要读取或修改文件，不要创建 Change、Definition、Ready 或 Accept。只回复 ${reply}。`,
      images: [], outputLocale: "zh-CN", permissionMode: "requestApproval", turnId: randomUUID(), messageSource: "composer", messageTitle: null,
    }, 300_000);
    assert.equal(turn.turn.status, "completed"); assert.equal(turn.session.adapter, "claude");
    assert.equal(turn.session.subject, null); assert.equal(turn.session.attemptId, null);
    assert.equal(turn.transcript.hasMore, false, "The no-tool assertion requires the complete transcript");
    const messages = turn.transcript.messages;
    assert.equal(messages.filter(message => message.kind === "toolCall").length, 0);
    assert.equal(messages.flatMap(message => message.parts).filter(part => part.kind === "toolCall").length, 0);
    const answer = messages.filter(message => message.kind === "assistantMessage")
      .flatMap(message => message.parts).filter(part => part.kind === "text" && part.messagePhase !== "commentary")
      .map(part => part.text).join("").trim();
    assert.equal(answer, reply);
    const after = { head: command("git", ["rev-parse", "HEAD"], projectPath),
      status: command("git", ["status", "--porcelain=v1", "--untracked-files=all"], projectPath), files: sourceSnapshot(projectPath) };
    assert.deepEqual(after, before, "The real conversation must preserve the isolated source tree and Git HEAD");
    save("read-only-turn.json", { sessionId: turn.session.id, turnId: turn.turn.id, status: turn.turn.status,
      reply: answer, toolCalls: 0, transcriptComplete: true, before, after });
    await waitForCmdQ(first);
    const second = await start("restart");
    assert.ok(second.started !== first.started || second.pid !== first.pid);
    await observeClaude(second, false);
    await call(second, "prepare_project", { projectId: project.id });
    await waitPreparation(second.endpoint, second.id, "get_project_preparation", { projectId: project.id });
    const sessions = await call<AgentSession[]>(second, "list_agent_sessions", { projectId: project.id });
    assert.equal(sessions.length, 1); assert.equal(sessions[0]?.id, turn.session.id);
    save("restart-readback.json", { sameProfile: true, firstPid: first.pid, firstStarted: first.started,
      secondPid: second.pid, secondStarted: second.started, retainedSessionId: turn.session.id, replayedPromptByScript: false });
    await waitForCmdQ(second);
    summary.status = "passed";
    stage("passed");
  } catch (error) {
    summary.status = "failed"; summary.failure = { phase, message: safeText(error) };
    if (current) {
      await diagnostics(current);
      summary.retainedApp = { pid: current.pid, started: current.started, endpoint: current.endpoint, ended: current.ended ?? null,
        action: "脚本不强制清理；若仍运行，由操作者仅对该隔离实例继续正常关闭。" };
      current.child.unref();
    }
    process.exitCode = 1;
    process.stderr.write(`${JSON.stringify(summary.failure)}\n`);
  } finally {
    save("summary.json", summary);
    process.stdout.write(`SDABLE_CLAUDE_CLOSE_NATIVE_EVIDENCE=${join(evidence, "summary.json")}\n`);
  }
}

await main();
