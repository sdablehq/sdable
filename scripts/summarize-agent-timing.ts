import { existsSync, readFileSync } from "node:fs";
import { homedir } from "node:os";
import path from "node:path";

type TimingData = {
  event?: string;
  sessionId?: string;
  turnId?: string;
  phase?: string;
  dispatchMs?: number;
  spawnMs?: number;
  initializeMs?: number;
  discovery?: boolean;
  method?: string;
  purpose?: string;
  durationMs?: number;
  ttftMs?: number | null;
  outcome?: string;
};

type TimingRecord = {
  kind?: string;
  timestampUnixMs?: number;
  data?: TimingData;
};

type Stats = {
  count: number;
  p50: number | null;
  p95: number | null;
  min: number | null;
  max: number | null;
};

type Options = {
  log: string;
  json: boolean;
  verbose: boolean;
};

function defaultLogPath(): string {
  const root =
    process.platform === "darwin"
      ? path.join(homedir(), "Library", "Application Support", "com.sdable.desktop")
      : process.platform === "win32"
        ? path.join(process.env.APPDATA ?? homedir(), "com.sdable.desktop")
        : path.join(homedir(), ".local", "share", "com.sdable.desktop");
  return path.join(root, "diagnostics", "host-diagnostics.log");
}

function usage(): string {
  return [
    "Summarize Host Agent timing observations.",
    "",
    "Options:",
    "  --log <path>   host-diagnostics.log (default: Sdable app data)",
    "  --json         Print machine-readable output",
    "  --verbose      Print every session timeline instead of the latest one",
    "  --help         Show this help",
  ].join("\n");
}

function parseArgs(argv: string[]): Options {
  const options: Options = { log: defaultLogPath(), json: false, verbose: false };
  for (let index = 0; index < argv.length; index += 1) {
    const argument = argv[index];
    switch (argument) {
      case "--log": {
        const value = argv[index + 1];
        if (value === undefined) throw new Error("--log requires a value");
        options.log = value;
        index += 1;
        break;
      }
      case "--json": options.json = true; break;
      case "--verbose": options.verbose = true; break;
      case "--help":
      case "-h":
        process.stdout.write(`${usage()}\n`);
        process.exit(0);
      default:
        throw new Error(`unknown argument: ${argument}`);
    }
  }
  return options;
}

function readRecords(logPath: string): TimingRecord[] {
  const candidates = [logPath, `${logPath}.1`];
  const records: TimingRecord[] = [];
  for (const candidate of candidates) {
    if (!existsSync(candidate)) continue;
    for (const line of readFileSync(candidate, "utf8").split("\n")) {
      const trimmed = line.trim();
      if (!trimmed.startsWith("{")) continue;
      try {
        const record = JSON.parse(trimmed) as TimingRecord;
        if (record.kind !== "agentTiming") continue;
        if (!record.data?.sessionId) continue;
        if (typeof record.timestampUnixMs !== "number") continue;
        records.push(record);
      } catch {
      }
    }
  }
  return records.sort((left, right) => left.timestampUnixMs! - right.timestampUnixMs!);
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

function stats(values: number[]): Stats {
  if (!values.length) return { count: 0, p50: null, p95: null, min: null, max: null };
  return {
    count: values.length,
    p50: percentile(values, 50),
    p95: percentile(values, 95),
    min: Math.round(Math.min(...values) * 10) / 10,
    max: Math.round(Math.max(...values) * 10) / 10,
  };
}

function format(value: number | null): string {
  return value === null ? "-" : `${value.toFixed(1)}ms`;
}

function describe(data: TimingData): string {
  switch (data.event) {
    case "phase":
      return `${data.phase}${data.turnId ? ` ${data.turnId}` : ""}`;
    case "processStartup":
      return data.discovery
        ? "processStartup discovery"
        : `processStartup spawn=${data.spawnMs?.toFixed(1)}ms initialize=${data.initializeMs?.toFixed(1)}ms`;
    case "sessionOpen":
      return `sessionOpen ${data.method} (${data.purpose}) ${data.durationMs?.toFixed(1)}ms`;
    case "firstDelta":
      return `firstDelta ${data.ttftMs === null || data.ttftMs === undefined ? "no-delta" : `${data.ttftMs.toFixed(1)}ms`} ${data.outcome ?? ""}`;
    default:
      return data.event ?? "unknown";
  }
}

function printLine(label: string, value: Stats): void {
  process.stdout.write(
    `  ${label.padEnd(26)} p50 ${format(value.p50).padStart(9)}   p95 ${format(value.p95).padStart(9)}   n=${value.count}\n`,
  );
}

function main(): void {
  const options = parseArgs(process.argv.slice(2));
  const records = readRecords(options.log);
  if (!records.length) {
    process.stdout.write(
      [
        `No agentTiming records found at ${options.log}`,
        "",
        "Run a build containing the diagnostics instrumentation, send a message,",
        "then run this script again. The Host also writes rotated records to",
        `${options.log}.1`,
        "",
      ].join("\n"),
    );
    process.exitCode = 1;
    return;
  }

  const queueWait: number[] = [];
  const admissionWait: number[] = [];
  const dispatch: number[] = [];
  const spawn: number[] = [];
  const spawnToInitialize: number[] = [];
  const initializeOnly: number[] = [];
  const sessionOpen = new Map<string, number[]>();
  const ttft: number[] = [];
  const enqueued = new Map<string, number>();
  const claimed = new Map<string, number>();

  for (const record of records) {
    const data = record.data!;
    const timestamp = record.timestampUnixMs!;
    if (data.event === "phase" && data.turnId) {
      const key = `${data.sessionId}\0${data.turnId}`;
      if (data.phase === "enqueued") {
        enqueued.set(key, timestamp);
      } else if (data.phase === "claimed") {
        claimed.set(key, timestamp);
        const start = enqueued.get(key);
        if (start !== undefined) queueWait.push(timestamp - start);
      } else if (data.phase === "admitted") {
        const start = claimed.get(key);
        if (start !== undefined) admissionWait.push(timestamp - start);
        if (typeof data.dispatchMs === "number") dispatch.push(data.dispatchMs);
      }
    } else if (data.event === "processStartup" && !data.discovery) {
      if (typeof data.spawnMs === "number") spawn.push(data.spawnMs);
      if (typeof data.spawnMs === "number" && typeof data.initializeMs === "number") {
        spawnToInitialize.push(data.spawnMs + data.initializeMs);
        initializeOnly.push(data.initializeMs);
      }
    } else if (data.event === "sessionOpen" && typeof data.durationMs === "number") {
      const key = `${data.method ?? "unknown"}/${data.purpose ?? "unknown"}`;
      const values = sessionOpen.get(key) ?? [];
      values.push(data.durationMs);
      sessionOpen.set(key, values);
    } else if (data.event === "firstDelta" && typeof data.ttftMs === "number") {
      ttft.push(data.ttftMs);
    }
  }

  const sessions = new Set(records.map((record) => record.data!.sessionId!));
  const summary = {
    log: options.log,
    records: records.length,
    sessions: sessions.size,
    queueWait: stats(queueWait),
    admissionWait: stats(admissionWait),
    dispatch: stats(dispatch),
    spawn: stats(spawn),
    spawnToInitialize: stats(spawnToInitialize),
    initializeOnly: stats(initializeOnly),
    sessionOpen: Object.fromEntries(
      [...sessionOpen.entries()].sort().map(([key, values]) => [key, stats(values)]),
    ),
    ttft: stats(ttft),
  };

  if (options.json) {
    process.stdout.write(`${JSON.stringify(summary, null, 2)}\n`);
    return;
  }

  process.stdout.write(
    `Agent timing summary\nlog: ${options.log}\nrecords: ${summary.records}   sessions: ${summary.sessions}\n\n`,
  );
  process.stdout.write("Queue\n");
  printLine("enqueue → claim", summary.queueWait);
  printLine("claim → admitted", summary.admissionWait);
  printLine("host dispatch", summary.dispatch);
  process.stdout.write("\nAgent process\n");
  printLine("spawn call", summary.spawn);
  printLine("spawn → initialize", summary.spawnToInitialize);
  printLine("initialize only", summary.initializeOnly);
  process.stdout.write("\nSession open\n");
  for (const [key, value] of Object.entries(summary.sessionOpen)) printLine(key, value);
  process.stdout.write("\nFirst delta\n");
  printLine("prompt → first delta", summary.ttft);

  const bySession = new Map<string, TimingRecord[]>();
  for (const record of records) {
    const session = record.data!.sessionId!;
    const list = bySession.get(session) ?? [];
    list.push(record);
    bySession.set(session, list);
  }
  const timelines = [...bySession.entries()].sort(
    (left, right) =>
      (right[1].at(-1)?.timestampUnixMs ?? 0) - (left[1].at(-1)?.timestampUnixMs ?? 0),
  );
  const selected = options.verbose ? timelines : timelines.slice(0, 1);
  for (const [session, events] of selected) {
    process.stdout.write(`\nSession ${session}\n`);
    for (const record of events.slice(options.verbose ? 0 : -20)) {
      const time = new Date(record.timestampUnixMs!).toISOString().slice(11, 23);
      process.stdout.write(`  ${time}  ${describe(record.data!)}\n`);
    }
  }
  if (!options.verbose && timelines.length > 1) {
    process.stdout.write(`\n(${timelines.length - 1} more session(s); use --verbose to show all)\n`);
  }
}

try {
  main();
} catch (error) {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
}
