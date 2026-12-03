import { accessSync, constants as fsConstants, existsSync } from "node:fs";
import { chmod, copyFile, mkdir, mkdtemp, rm } from "node:fs/promises";
import { spawn, type ChildProcess } from "node:child_process";
import { tmpdir } from "node:os";
import path from "node:path";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";

type Adapter = "codex" | "claude";

type Options = {
  adapter: Adapter;
  connector: string;
  executable: string;
  node: string;
  iterations: number;
  timeoutMs: number;
  workspace: string | null;
  codexHome: string | null;
  useUserHome: boolean;
  copyAuth: boolean;
  authFile: string | null;
  sessionNew: boolean;
  sessionsPerProcess: number;
  loadSessions: boolean;
  loadSessionId: string | null;
  loadCwd: string | null;
  json: boolean;
  keepTemp: boolean;
};

type SessionNewResult = {
  index: number;
  providerSessionId: string;
  cwd: string;
  durationMs: number;
};

type RunResult = {
  iteration: number;
  ok: boolean;
  spawnMs: number | null;
  spawnToInitializeMs: number | null;
  sessions: SessionNewResult[];
  loadSpawnToInitializeMs: number | null;
  loadMs: number | null;
  totalMs: number;
  error: string | null;
  loadError: string | null;
  stderr: string | null;
  loadStderr: string | null;
};

type Preset = {
  repoConnector: string | null;
  installedConnector: string;
  executableEnv: string;
  defaultExecutables: string[];
};

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(scriptDir, "..");
const home = process.env.HOME ?? tmpdir();
const appData =
  process.platform === "darwin"
    ? path.join(home, "Library", "Application Support", "com.sdable.desktop")
    : process.platform === "win32"
      ? path.join(process.env.APPDATA ?? home, "com.sdable.desktop")
      : path.join(home, ".local", "share", "com.sdable.desktop");

const presets: Record<Adapter, Preset> = {
  codex: {
    repoConnector: path.join(repoRoot, "connectors", "codex", "dist", "index.js"),
    installedConnector: path.join(
      appData,
      "agent-connectors",
      "codex",
      "node_modules",
      "@sdable",
      "codex-acp",
      "dist",
      "index.js",
    ),
    executableEnv: "CODEX_PATH",
    defaultExecutables: [
      path.join(home, ".local", "bin", "codex"),
      path.join(home, "bin", "codex"),
      "/opt/homebrew/bin/codex",
      "/usr/local/bin/codex",
    ],
  },
  claude: {
    repoConnector: null,
    installedConnector: path.join(
      appData,
      "agent-connectors",
      "claude",
      "node_modules",
      "@agentclientprotocol",
      "claude-agent-acp",
      "dist",
      "index.js",
    ),
    executableEnv: "CLAUDE_CODE_EXECUTABLE",
    defaultExecutables: [
      path.join(home, ".local", "bin", "claude"),
      path.join(home, "bin", "claude"),
      "/opt/homebrew/bin/claude",
      "/usr/local/bin/claude",
    ],
  },
};

function usage(): string {
  return [
    "Measure real Agent cold start (spawn + ACP initialize + session/new).",
    "",
    "Options:",
    "  --adapter <codex|claude>   Adapter preset (default: codex)",
    "  --connector <path>         Connector entry (default: installed app data, then repo build)",
    "  --executable <path>        Provider CLI executable",
    "  --node <path>              Node executable used to launch the connector (default: current Node)",
    "  --iterations <n>           Cold starts to measure (default: 10)",
    "  --timeout-ms <n>           Per-request timeout (default: 60000)",
    "  --cwd <path>               Working directory passed to session/new (default: temporary)",
    "  --codex-home <path>        CODEX_HOME for codex (default: isolated temporary)",
    "  --use-user-home            Use the user's provider home instead of an isolated one",
    "  --copy-auth                Copy ~/.codex/auth.json into the isolated codex home",
    "  --auth-file <path>         Auth file used by --copy-auth (default: ~/.codex/auth.json)",
    "  --sessions-per-process <n> session/new calls per connector process (default: 1)",
    "  --load-sessions            Measure session/load of the first session created in this run",
    "  --load-session-id <id>     Measure session/load of an existing provider session",
    "  --load-cwd <path>          Working directory of --load-session-id",
    "                             (Codex needs an existing rollout; a fresh session/new has none)",
    "  --no-session-new           Measure spawn + initialize only",
    "  --json                     Print machine-readable output",
    "  --keep-temp                Keep temporary workspace/home for inspection",
    "  --help                     Show this help",
    "",
    "No model prompt is sent. Codex uses an isolated CODEX_HOME by default;",
    "Claude uses the user's Claude configuration. --copy-auth applies to codex only.",
  ].join("\n");
}

function expandHome(value: string): string {
  return value.startsWith("~/") ? path.join(home, value.slice(2)) : value;
}

function isExecutable(file: string): boolean {
  try {
    accessSync(file, fsConstants.X_OK);
    return true;
  } catch {
    return false;
  }
}

function findOnPath(name: string): string | null {
  for (const directory of (process.env.PATH ?? "").split(path.delimiter)) {
    if (!directory) continue;
    const candidate = path.join(directory, name);
    if (isExecutable(candidate)) return candidate;
  }
  return null;
}

function firstExisting(paths: Array<string | null>): string | null {
  for (const candidate of paths) {
    if (candidate && existsSync(candidate)) return candidate;
  }
  return null;
}

function parseArgs(argv: string[]): Options {
  const options: Options = {
    adapter: "codex",
    connector: "",
    executable: "",
    node: process.execPath,
    iterations: 10,
    timeoutMs: 60_000,
    workspace: null,
    codexHome: null,
    useUserHome: false,
    copyAuth: false,
    authFile: null,
    sessionNew: true,
    sessionsPerProcess: 1,
    loadSessions: false,
    loadSessionId: null,
    loadCwd: null,
    json: false,
    keepTemp: false,
  };
  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    const next = () => {
      const value = argv[index + 1];
      if (value === undefined) throw new Error(`${argument} requires a value`);
      index += 1;
      return value;
    };
    switch (argument) {
      case "--adapter": {
        const adapter = next();
        if (adapter !== "codex" && adapter !== "claude") {
          throw new Error(`unsupported adapter: ${adapter}`);
        }
        options.adapter = adapter;
        break;
      }
      case "--connector": options.connector = expandHome(next()); break;
      case "--executable": options.executable = expandHome(next()); break;
      case "--node": options.node = expandHome(next()); break;
      case "--iterations": options.iterations = Number(next()); break;
      case "--timeout-ms": options.timeoutMs = Number(next()); break;
      case "--cwd": options.workspace = expandHome(next()); break;
      case "--codex-home": options.codexHome = expandHome(next()); break;
      case "--use-user-home": options.useUserHome = true; break;
      case "--copy-auth": options.copyAuth = true; break;
      case "--auth-file": options.authFile = expandHome(next()); break;
      case "--sessions-per-process": options.sessionsPerProcess = Number(next()); break;
      case "--load-sessions": options.loadSessions = true; break;
      case "--load-session-id": options.loadSessionId = next(); break;
      case "--load-cwd": options.loadCwd = expandHome(next()); break;
      case "--no-session-new": options.sessionNew = false; break;
      case "--json": options.json = true; break;
      case "--keep-temp": options.keepTemp = true; break;
      case "--help":
      case "-h":
        process.stdout.write(`${usage()}\n`);
        process.exit(0);
      default:
        throw new Error(`unknown argument: ${argument}`);
    }
  }
  if (!Number.isInteger(options.iterations) || options.iterations < 1) {
    throw new Error("--iterations must be a positive integer");
  }
  if (!Number.isFinite(options.timeoutMs) || options.timeoutMs < 1) {
    throw new Error("--timeout-ms must be a positive number");
  }
  if (!Number.isInteger(options.sessionsPerProcess) || options.sessionsPerProcess < 1) {
    throw new Error("--sessions-per-process must be a positive integer");
  }
  if (options.loadSessions && !options.sessionNew) {
    throw new Error("--load-sessions requires session/new; remove --no-session-new");
  }
  if ((options.loadSessionId === null) !== (options.loadCwd === null)) {
    throw new Error("--load-session-id and --load-cwd must be provided together");
  }
  if (options.loadSessionId !== null && options.loadSessions) {
    throw new Error("use either --load-sessions or --load-session-id, not both");
  }
  return options;
}

function resolveOptions(options: Options): Options {
  const preset = presets[options.adapter];
  const connector = options.connector
    ? options.connector
    : firstExisting([preset.installedConnector, preset.repoConnector]);
  if (!connector || !existsSync(connector)) {
    throw new Error(
      `cannot find the ${options.adapter} connector; pass --connector <path>.\n` +
        `tried: ${[options.connector, preset.installedConnector, preset.repoConnector]
          .filter(Boolean)
          .join(", ")}`,
    );
  }
  const executable = options.executable
    ? options.executable
    : firstExisting([process.env[preset.executableEnv] ?? null, ...preset.defaultExecutables]) ??
      findOnPath(options.adapter === "codex" ? "codex" : "claude");
  if (!executable) {
    throw new Error(
      `cannot find the ${options.adapter} executable; pass --executable <path> ` +
        `or set ${preset.executableEnv}`,
    );
  }
  if (!isExecutable(executable)) {
    throw new Error(`provider executable is not executable: ${executable}`);
  }
  if (!isExecutable(options.node)) {
    throw new Error(`node executable is not executable: ${options.node}`);
  }
  return { ...options, connector, executable };
}

class AcpClient {
  private readonly child: ChildProcess;
  private readonly pending = new Map<
    number,
    { method: string; resolve: (value: unknown) => void; reject: (error: Error) => void }
  >();
  private nextId = 1;
  private stderrTail = "";

  constructor(child: ChildProcess) {
    this.child = child;
    if (child.stderr) {
      child.stderr.on("data", (chunk: Buffer) => {
        this.stderrTail = (this.stderrTail + chunk.toString()).slice(-4000);
      });
    }
    if (child.stdout) {
      const lines = createInterface({ input: child.stdout, crlfDelay: Infinity });
      lines.on("line", (line) => this.observe(line));
    }
    child.on("exit", (code, signal) => {
      this.failAll(new Error(`connector exited (code=${code}, signal=${signal})`));
    });
    child.on("error", (error) => {
      this.failAll(error instanceof Error ? error : new Error(String(error)));
    });
  }

  get stderr(): string {
    return this.stderrTail;
  }

  private observe(line: string): void {
    const trimmed = line.trim();
    if (!trimmed.startsWith("{")) return;
    let message: Record<string, unknown>;
    try {
      message = JSON.parse(trimmed) as Record<string, unknown>;
    } catch {
      return;
    }
    const id = message.id;
    if (typeof id !== "number") return;
    const pending = this.pending.get(id);
    if (!pending) return;
    this.pending.delete(id);
    if (message.error !== undefined) {
      pending.reject(new Error(`${pending.method} failed: ${JSON.stringify(message.error)}`));
      return;
    }
    pending.resolve(message.result);
  }

  private failAll(error: Error): void {
    for (const pending of this.pending.values()) pending.reject(error);
    this.pending.clear();
  }

  request(method: string, params: Record<string, unknown>, timeoutMs: number): Promise<unknown> {
    const id = this.nextId;
    this.nextId += 1;
    return new Promise((resolve, reject) => {
      const timer = setTimeout(() => {
        this.pending.delete(id);
        reject(new Error(`${method} timed out after ${timeoutMs}ms`));
      }, timeoutMs);
      this.pending.set(id, {
        method,
        resolve: (value) => {
          clearTimeout(timer);
          resolve(value);
        },
        reject: (error) => {
          clearTimeout(timer);
          reject(error);
        },
      });
      this.child.stdin?.write(`${JSON.stringify({ jsonrpc: "2.0", id, method, params })}\n`);
    });
  }

  close(): void {
    this.child.stdin?.end();
  }
}

function waitForSpawn(child: ChildProcess): Promise<void> {
  return new Promise((resolve, reject) => {
    child.once("spawn", () => resolve());
    child.once("error", (error) => reject(error));
  });
}

function stopProcessTree(child: ChildProcess): Promise<void> {
  return new Promise((resolve) => {
    if (child.exitCode !== null || child.signalCode !== null) {
      resolve();
      return;
    }
    const pid = child.pid;
    const kill = (signal: NodeJS.Signals) => {
      try {
        if (pid && process.platform !== "win32") process.kill(-pid, signal);
        else child.kill(signal);
      } catch {
      }
    };
    const timer = setTimeout(() => {
      kill("SIGKILL");
      setTimeout(resolve, 300);
    }, 3000);
    child.once("exit", () => {
      clearTimeout(timer);
      resolve();
    });
    kill("SIGTERM");
  });
}

function percentile(values: number[], percentileValue: number): number | null {
  if (!values.length) return null;
  const sorted = [...values].sort((left, right) => left - right);
  const index = Math.min(
    sorted.length - 1,
    Math.max(0, Math.ceil((percentileValue / 100) * sorted.length) - 1),
  );
  return Math.round(sorted[index]! * 10) / 10;
}

type Connection = {
  child: ChildProcess;
  client: AcpClient;
  spawnMs: number;
  spawnToInitializeMs: number;
};

async function openConnection(
  options: Options,
  codexHome: string | null,
): Promise<Connection> {
  const environment: NodeJS.ProcessEnv = { ...process.env, NO_BROWSER: "1" };
  if (options.adapter === "codex") {
    environment.CODEX_PATH = options.executable;
    if (codexHome) environment.CODEX_HOME = codexHome;
  } else {
    environment.CLAUDE_CODE_EXECUTABLE = options.executable;
  }
  const started = performance.now();
  const child = spawn(options.node, [options.connector, options.executable], {
    cwd: path.dirname(options.executable),
    env: environment,
    stdio: ["pipe", "pipe", "pipe"],
    detached: process.platform !== "win32",
  });
  const client = new AcpClient(child);
  try {
    await waitForSpawn(child);
    const spawnMs = performance.now() - started;
    await client.request(
      "initialize",
      {
        protocolVersion: 1,
        clientInfo: { name: "sdable-cold-start-benchmark", version: "0.0.0" },
        clientCapabilities: {},
      },
      options.timeoutMs,
    );
    return { child, client, spawnMs, spawnToInitializeMs: performance.now() - started };
  } catch (error) {
    client.close();
    await stopProcessTree(child);
    throw error;
  }
}

async function closeConnection(connection: Connection): Promise<void> {
  connection.client.close();
  await stopProcessTree(connection.child);
}

async function runIteration(
  options: Options,
  workspaceRoot: string,
  codexHome: string | null,
  iteration: number,
): Promise<RunResult> {
  const started = performance.now();
  const sessions: SessionNewResult[] = [];
  let spawnMs: number | null = null;
  let spawnToInitializeMs: number | null = null;
  let loadSpawnToInitializeMs: number | null = null;
  let loadMs: number | null = null;
  let errorMessage: string | null = null;
  let loadErrorMessage: string | null = null;
  let stderr: string | null = null;
  let loadStderr: string | null = null;
  let connection: Connection | null = null;
  try {
    connection = await openConnection(options, codexHome);
    spawnMs = connection.spawnMs;
    spawnToInitializeMs = connection.spawnToInitializeMs;
    if (options.sessionNew) {
      for (let index = 1; index <= options.sessionsPerProcess; index += 1) {
        const cwd = path.join(workspaceRoot, `session-${iteration}-${index}`);
        await mkdir(cwd, { recursive: true });
        const sessionStarted = performance.now();
        const result = (await connection.client.request(
          "session/new",
          {
            cwd,
            additionalDirectories: [],
            mcpServers: [],
            _meta: {},
          },
          options.timeoutMs,
        )) as { sessionId?: unknown };
        if (typeof result.sessionId !== "string" || result.sessionId.length === 0) {
          throw new Error("session/new returned no sessionId");
        }
        sessions.push({
          index,
          providerSessionId: result.sessionId,
          cwd,
          durationMs: performance.now() - sessionStarted,
        });
      }
    }
  } catch (error) {
    errorMessage = error instanceof Error ? error.message : String(error);
    stderr = connection?.client.stderr.trim() || null;
  } finally {
    if (connection) await closeConnection(connection);
  }

  const loadTarget =
    options.loadSessionId !== null && options.loadCwd !== null
      ? { providerSessionId: options.loadSessionId, cwd: options.loadCwd }
      : options.loadSessions && sessions[0]
        ? { providerSessionId: sessions[0].providerSessionId, cwd: sessions[0].cwd }
        : null;
  if (errorMessage === null && loadTarget) {
    let loadConnection: Connection | null = null;
    try {
      loadConnection = await openConnection(options, codexHome);
      loadSpawnToInitializeMs = loadConnection.spawnToInitializeMs;
      const loadStarted = performance.now();
      await loadConnection.client.request(
        "session/load",
        {
          sessionId: loadTarget.providerSessionId,
          cwd: loadTarget.cwd,
          mcpServers: [],
          additionalDirectories: [],
        },
        options.timeoutMs,
      );
      loadMs = performance.now() - loadStarted;
    } catch (error) {
      loadErrorMessage = error instanceof Error ? error.message : String(error);
      loadStderr = loadConnection?.client.stderr.trim() || null;
    } finally {
      if (loadConnection) await closeConnection(loadConnection);
    }
  }

  return {
    iteration,
    ok: errorMessage === null && loadErrorMessage === null,
    spawnMs,
    spawnToInitializeMs,
    sessions,
    loadSpawnToInitializeMs,
    loadMs,
    totalMs: performance.now() - started,
    error: errorMessage,
    loadError: loadErrorMessage,
    stderr,
    loadStderr,
  };
}

function formatMilliseconds(value: number | null): string {
  return value === null ? "-" : `${value.toFixed(1)}`;
}

function summarize(values: number[]): { count: number; p50: number | null; p95: number | null } {
  return {
    count: values.length,
    p50: percentile(values, 50),
    p95: percentile(values, 95),
  };
}

async function main(): Promise<void> {
  const options = resolveOptions(parseArgs(process.argv.slice(2)));
  const temporaryPaths: string[] = [];
  const workspace =
    options.workspace !== null
      ? options.workspace
      : await mkdtemp(path.join(tmpdir(), "sdable-cold-start-workspace-")).then((path) => {
          temporaryPaths.push(path);
          return path;
        });
  let codexHome: string | null = null;
  if (options.adapter === "codex" && !options.useUserHome) {
    codexHome =
      options.codexHome ??
      (await mkdtemp(path.join(tmpdir(), "sdable-cold-start-home-")).then((path) => {
        temporaryPaths.push(path);
        return path;
      }));
  } else if (options.codexHome) {
    codexHome = options.codexHome;
  }
  let authCopied = false;
  const runs: RunResult[] = [];
  try {
    if (options.copyAuth) {
      if (options.adapter !== "codex") {
        throw new Error("--copy-auth is only supported for codex");
      }
      if (!codexHome) {
        throw new Error("--copy-auth requires an isolated codex home (omit --use-user-home)");
      }
      const authSource = options.authFile ?? path.join(home, ".codex", "auth.json");
      if (!existsSync(authSource)) {
        throw new Error(`auth file not found: ${authSource}`);
      }
      await mkdir(codexHome, { recursive: true });
      const authTarget = path.join(codexHome, "auth.json");
      await copyFile(authSource, authTarget);
      await chmod(authTarget, 0o600);
      authCopied = true;
    }
    for (let iteration = 1; iteration <= options.iterations; iteration += 1) {
      const result = await runIteration(options, workspace, codexHome, iteration);
      runs.push(result);
      if (!options.json) {
        process.stdout.write(
          [
            String(result.iteration).padStart(3),
            formatMilliseconds(result.spawnMs).padStart(10),
            formatMilliseconds(result.spawnToInitializeMs).padStart(18),
            result.sessions.map((session) => formatMilliseconds(session.durationMs)).join(",") || "-",
            formatMilliseconds(result.loadMs).padStart(12),
            formatMilliseconds(result.totalMs).padStart(10),
            result.ok
              ? "ok"
              : `failed: ${[result.error, result.loadError].filter(Boolean).join("; ")}`,
          ].join("  ") + "\n",
        );
        for (const diagnostic of [result.stderr, result.loadStderr]) {
          if (!result.ok && diagnostic) {
            process.stdout.write(`${diagnostic.split("\n").slice(-5).join("\n")}\n`);
          }
        }
      }
    }
  } finally {
    if (!options.keepTemp) {
      for (const temporaryPath of temporaryPaths) {
        await rm(temporaryPath, { recursive: true, force: true }).catch(() => {});
      }
    }
  }

  const successful = runs.filter((run) => run.ok);
  const initialized = runs.filter((run) => run.spawnToInitializeMs !== null);
  const opened = runs.filter((run) => run.sessions.length > 0);
  const allSessions = runs.flatMap((run) => run.sessions);
  const firstSessions = runs.flatMap((run) => (run.sessions[0] ? [run.sessions[0]] : []));
  const subsequentSessions = runs.flatMap((run) => run.sessions.slice(1));
  const summary = {
    spawnMs: summarize(initialized.flatMap((run) => (run.spawnMs === null ? [] : [run.spawnMs]))),
    spawnToInitializeMs: summarize(
      initialized.flatMap((run) =>
        run.spawnToInitializeMs === null ? [] : [run.spawnToInitializeMs],
      ),
    ),
    sessionNewMs: summarize(allSessions.map((session) => session.durationMs)),
    firstSessionNewMs: summarize(firstSessions.map((session) => session.durationMs)),
    subsequentSessionNewMs: summarize(subsequentSessions.map((session) => session.durationMs)),
    loadSpawnToInitializeMs: summarize(
      runs.flatMap((run) =>
        run.loadSpawnToInitializeMs === null ? [] : [run.loadSpawnToInitializeMs],
      ),
    ),
    loadMs: summarize(runs.flatMap((run) => (run.loadMs === null ? [] : [run.loadMs]))),
    totalMs: summarize(initialized.map((run) => run.totalMs)),
  };
  const firstInitialized = initialized[0];
  const firstOpened = opened[0];
  const firstRun = firstInitialized
    ? {
        spawnToInitializeMs: firstInitialized.spawnToInitializeMs,
        firstSessionNewMs: firstOpened?.sessions[0]?.durationMs ?? null,
        loadMs: firstOpened?.loadMs ?? null,
        totalMs: firstOpened?.totalMs ?? firstInitialized.totalMs,
      }
    : null;
  const result = {
    adapter: options.adapter,
    connector: options.connector,
    executable: options.executable,
    node: options.node,
    iterations: options.iterations,
    sessionsPerProcess: options.sessionsPerProcess,
    loadSessions: options.loadSessions,
    workspace,
    codexHome,
    usedUserHome: options.adapter === "codex" ? options.useUserHome : true,
    authCopied,
    sessionNew: options.sessionNew,
    runs,
    summary,
    firstRun,
    initializeFailures: runs.length - initialized.length,
    loadFailures: runs.filter((run) => run.loadError !== null).length,
    failures: runs.length - successful.length,
  };
  if (options.json) {
    process.stdout.write(`${JSON.stringify(result, null, 2)}\n`);
  } else {
    process.stdout.write(
      [
        "",
        `adapter: ${result.adapter}`,
        `connector: ${result.connector}`,
        `executable: ${result.executable}`,
        `workspace: ${result.workspace}`,
        `provider home: ${result.usedUserHome ? "user" : codexHome}`,
        "",
        `first cold run      spawn → initialize ${formatMilliseconds(firstRun?.spawnToInitializeMs ?? null)}ms   session/new #1 ${formatMilliseconds(firstRun?.firstSessionNewMs ?? null)}ms   session/load ${formatMilliseconds(firstRun?.loadMs ?? null)}ms   total ${formatMilliseconds(firstRun?.totalMs ?? null)}ms`,
        `spawn → initialize   p50 ${formatMilliseconds(summary.spawnToInitializeMs.p50)}ms   p95 ${formatMilliseconds(summary.spawnToInitializeMs.p95)}ms   (n=${summary.spawnToInitializeMs.count})`,
        `session/new #1       p50 ${formatMilliseconds(summary.firstSessionNewMs.p50)}ms   p95 ${formatMilliseconds(summary.firstSessionNewMs.p95)}ms   (n=${summary.firstSessionNewMs.count})`,
        `session/new #2+      p50 ${formatMilliseconds(summary.subsequentSessionNewMs.p50)}ms   p95 ${formatMilliseconds(summary.subsequentSessionNewMs.p95)}ms   (n=${summary.subsequentSessionNewMs.count})`,
        `session/new all     p50 ${formatMilliseconds(summary.sessionNewMs.p50)}ms   p95 ${formatMilliseconds(summary.sessionNewMs.p95)}ms   (n=${summary.sessionNewMs.count})`,
        `session/load         p50 ${formatMilliseconds(summary.loadMs.p50)}ms   p95 ${formatMilliseconds(summary.loadMs.p95)}ms   (n=${summary.loadMs.count})`,
        `total               p50 ${formatMilliseconds(summary.totalMs.p50)}ms   p95 ${formatMilliseconds(summary.totalMs.p95)}ms   (n=${summary.totalMs.count})`,
        `failures: ${result.failures}`,
        "",
      ].join("\n"),
    );
    if (
      runs.some(
        (run) =>
          run.error?.includes("Authentication required") ||
          run.loadError?.includes("Authentication required"),
      )
    ) {
      process.stdout.write(
        "hint: provider authentication is required; retry with --copy-auth or --use-user-home.\n",
      );
    }
    if (runs.some((run) => run.loadError?.includes("no rollout found"))) {
      process.stdout.write(
        "hint: a fresh session/new has no provider rollout yet; provide --load-session-id and --load-cwd for an existing session.\n",
      );
    }
    if (options.keepTemp && authCopied) {
      process.stderr.write(
        "warning: --keep-temp keeps the copied auth file in the temporary codex home.\n",
      );
    }
  }
  if (!successful.length) process.exitCode = 1;
}

main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
