import { invoke } from "../../../lib/desktopInvoke";
import type { AppResponse } from "../../../types/errors";

export type Group = {
  kind: "preview" | "agent";
  project?: string;
  projectName?: string;
  attempt?: string;
  change?: string;
  title?: string;
  workspace?: string;
  session?: string;
  generation?: string;
  measured?: boolean;
  shared?: boolean;
  partial?: boolean;
  diagnostics?: AppResponse[];
};
export type Row = {
  pid: number;
  birth: number;
  parent: number;
  descendant: boolean;
  kind: "host" | "unassigned" | "shared" | "work";
  owner: number | null;
  name: string;
  cpu: number;
  rss: number;
  read: number | null;
  write: number | null;
  cpuMs: number | null;
  footprint: number | null;
};
type Meter = { count: number; bytes: number; micros: number };
export type Inventory = { groups: Group[]; problems: { project?: string; failure: AppResponse }[] };
export type Sweep = Inventory & {
  at: number;
  groups: Group[];
  rows: Row[];
  scanned: number;
  missed: number;
  limited: number;
  failures: number;
  duration: number;
  logical: { read: Meter; write: Meter };
};
export type Machine = {
  at: number;
  cores: number;
  load?: number;
  busyTicks?: number;
  idleTicks?: number;
  free?: number;
  memory: number;
  available?: number;
  pressure?: number;
  battery?: boolean;
  lowPower: boolean;
  thermal: number;
  locked?: boolean;
  idle?: number;
  volumes: { app: boolean; work: boolean; free: number; total: number }[];
};
export type Level = "normal" | "elevated" | "severe";
type Alarm = { level: Level; since: number; missed: number };
export type Load = {
  machine: Machine;
  volume: Machine["volumes"][number] | undefined;
  cpu?: number | undefined;
  memory: Alarm;
  queue: Alarm;
  disk: Alarm;
};
const inactive: Alarm = { level: "normal", since: 0, missed: 0 };
function episode(last: Alarm = inactive, level: Level | undefined, at: number): Alarm {
  if (!level) return last.missed < 5 ? { ...last, missed: last.missed + 1 } : { ...inactive, missed: 6 };
  return { level, since: level === last.level ? last.since : at, missed: 0 };
}
export function measure(machine: Machine, previous?: Load): Load {
  const old =
    previous && machine.at - previous.machine.at < 30_000 && machine.at > previous.machine.at ? previous : undefined;
  const busy = (machine.busyTicks ?? NaN) - (old?.machine.busyTicks ?? NaN);
  const idle = (machine.idleTicks ?? NaN) - (old?.machine.idleTicks ?? NaN);
  const cpu = busy >= 0 && idle >= 0 && busy + idle > 0 ? busy / (busy + idle) : undefined;
  function pressure(disk: Machine["volumes"][number]) {
    const low = (gib: number, ratio: number, prior: boolean) =>
      disk.free < Math.min(gib * 1024 ** 3, disk.total * ratio) * (prior ? 1.25 : 1);
    if (low(5, 0.05, old?.disk.level === "severe")) return 2;
    return low(20, 0.15, !!old && old.disk.level !== "normal") ? 1 : 0;
  }
  const volume = machine.volumes
    .filter((v) => v.work || v.app)
    .sort((a, b) => pressure(b) - pressure(a) || a.free - b.free)[0];
  const wait = (machine.load ?? 0) / machine.cores;
  const saturated = cpu !== undefined && cpu >= 0.9;
  return {
    machine,
    volume,
    cpu,
    memory: episode(
      old?.memory,
      machine.pressure === undefined
        ? undefined
        : machine.pressure >= 4
          ? "severe"
          : machine.pressure >= 2
            ? "elevated"
            : "normal",
      machine.at,
    ),
    queue: episode(
      old?.queue,
      machine.load === undefined || cpu === undefined
        ? undefined
        : saturated && wait >= (old?.queue.level === "severe" ? 1.2 : 3)
          ? "severe"
          : saturated && wait >= (old?.queue.level === "normal" ? 1.5 : 0.6)
            ? "elevated"
            : "normal",
      machine.at,
    ),
    disk: episode(old?.disk, volume ? (["normal", "elevated", "severe"] as const)[pressure(volume)] : undefined, machine.at),
  };
}
export function interval(machine?: Machine) {
  return machine?.locked || machine?.lowPower || (machine?.thermal ?? 0) >= 2 ? 15000 : machine?.battery ? 5000 : 2000;
}
// A visibility epoch owns its request. The Host serializes overlapping process snapshots.
export function observe() {
  return invoke<Sweep>("read_resource_overview", { inventoryOnly: false }, { reportFailure: false });
}
export function readInventory() {
  return invoke<Inventory>("read_resource_overview", { inventoryOnly: true }, { reportFailure: false });
}
export function bytes(n?: number | null) {
  if (n == null) return "—";
  if (n < 1024) return n.toFixed(0) + " B";
  const ix = Math.min(4, Math.floor(Math.log(n) / Math.log(1024)));
  return (n / 1024 ** ix).toFixed(1) + " " + ["B", "KiB", "MiB", "GiB", "TiB"][ix];
}
export const percent = (value?: number) => (value === undefined ? "—" : (100 * value).toFixed(1) + "%");
export const clock = (at: number) => new Date(at).toLocaleTimeString();
export const identity = (row: Row) => row.pid + "/" + row.birth;
export const groupKey = (g: Group) => JSON.stringify([g.project, g.attempt, g.session, g.generation]);
export function total(rows: readonly Row[], key: "cpu" | "rss" | "footprint" | "read" | "write" | "cpuMs") {
  return !rows.length || rows.some((p) => p[key] == null) ? undefined : rows.reduce((n, p) => n + (p[key] ?? 0), 0);
}
export function label(g: Group) {
  return g.title || g.session || g.attempt || "Agent";
}
