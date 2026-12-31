import { groupKey, identity, total, type Row, type Sweep } from "./model";

type Entry = { data: Sweep; size: number };
const samples: Entry[] = [];
let entries = 0;
let size = 0;
export function retain(data: Sweep) {
  if (samples.at(-1)?.data.at === data.at) return;
  if ((samples.at(-1)?.data.at ?? 0) > data.at) {
    entries = size = samples.length = 0;
  }
  const clean = { ...data, problems: [], groups: data.groups.map(({ diagnostics: _, ...group }) => group) };
  const sample = { data: clean, size: JSON.stringify(clean).length * 2 };
  samples.push(sample);
  size += sample.size;
  entries += data.rows.length;
  while (
    samples.length &&
    (samples.length > 3600 || entries > 20000 || size > 16 * 1024 ** 2 || data.at - samples[0]!.data.at > 3600000)
  ) {
    const e = samples.shift()!;
    size -= e.size;
    entries -= e.data.rows.length;
  }
}
export function deltas(row: Row, prior: Row | undefined, elapsed: number) {
  const diff = (key: "read" | "write" | "cpuMs") => {
    const a = prior?.[key],
      b = row[key];
    return elapsed > 0 && elapsed <= 30000 && a != null && b != null && b >= a ? b - a : undefined;
  };
  return { read: diff("read"), write: diff("write"), cpuMs: diff("cpuMs") };
}
export function rates(sweep: Sweep) {
  const prior = samples.at(-2)?.data;
  const map = new Map(prior?.rows.map((row) => [identity(row), row]));
  const elapsed = sweep.at - (prior?.at ?? sweep.at);
  const rates = new Map<string, { read?: number | undefined; write?: number | undefined }>();
  let started = 0;
  for (const row of sweep.rows) {
    const key = identity(row);
    const before = map.get(key);
    const diff = deltas(row, before, elapsed);
    if (!before) started++;
    rates.set(key, {
      read: diff.read == null ? undefined : (diff.read * 1000) / elapsed,
      write: diff.write == null ? undefined : (diff.write * 1000) / elapsed,
    });
    map.delete(key);
  }
  return { rates, started: prior ? started : undefined, ended: prior ? map.size : undefined };
}
type Bucket = {
  at: number;
  count: number;
  cpu: number;
  peak: number;
  rss: number;
  processes: number;
  read?: number;
  write?: number;
};
type Summary = {
  row: Row;
  first: number;
  last: number;
  count: number;
  cpu: number;
  peak: number;
  rss: number;
  cpuMs?: number;
  read?: number;
  write?: number;
  work: string;
};
export function timeline(minutes: number, filter: string, now: number) {
  const span = minutes * 60000;
  const width = minutes === 5 ? 15000 : span / 30;
  const start = now - span;
  const buckets: Bucket[] = Array.from({ length: span / width }, (_, i) => ({
    at: start + i * width,
    count: 0,
    cpu: 0,
    peak: 0,
    rss: 0,
    processes: 0,
  }));
  const processes = new Map<string, Summary>();
  const groups = new Map<string, string>();
  let prior = new Map<string, Row>();
  let previous = 0;
  for (const { data } of samples) {
    if (data.at < start - 30000 || data.at > now) continue;
    const elapsed = data.at - previous;
    const next = new Map<string, Row>();
    const bucket = buckets[Math.min(buckets.length - 1, Math.floor((data.at - start) / width))];
    const included: Row[] = [];
    for (const row of data.rows) {
      const group = row.owner == null ? undefined : data.groups[row.owner];
      const scope = group ? groupKey(group) : row.kind;
      const work = group
        ? [group.title, group.attempt ?? group.session ?? "Agent", group.generation?.slice(-8)].filter(Boolean).join(" · ")
        : row.kind;
      if (bucket && group) groups.set(scope, work);
      if (filter && (filter === "backend" ? row.kind !== "host" && !row.descendant : filter !== scope)) continue;
      const key = JSON.stringify([identity(row), scope]);
      next.set(key, row);
      if (!bucket) continue;
      included.push(row);
      const delta = deltas(row, prior.get(key), elapsed);
      const p: Summary = processes.get(key) ?? {
        row,
        first: data.at,
        last: data.at,
        count: 0,
        cpu: 0,
        peak: 0,
        rss: 0,
        work,
      };
      p.row = row;
      p.last = data.at;
      p.count++;
      p.cpu += row.cpu;
      p.peak = Math.max(p.peak, row.cpu);
      p.rss = Math.max(p.rss, row.rss);
      for (const k of ["cpuMs", "read", "write"] as const) {
        const n = delta[k];
        if (n === undefined) continue;
        const amount = n * Math.min(1, (data.at - start) / elapsed);
        p[k] = (p[k] ?? 0) + amount;
        if (k !== "cpuMs") bucket[k] = (bucket[k] ?? 0) + amount;
      }
      processes.set(key, p);
    }
    if (bucket && included.length) {
      const cpu = total(included, "cpu") ?? 0;
      bucket.count++;
      bucket.cpu += cpu;
      bucket.peak = Math.max(bucket.peak, cpu);
      bucket.rss = Math.max(bucket.rss, total(included, "rss") ?? 0);
      bucket.processes = Math.max(bucket.processes, included.length);
    }
    previous = data.at;
    prior = next;
  }
  return {
    buckets,
    groups,
    processes: [...processes.values()].sort((a, b) => (b.cpuMs ?? 0) - (a.cpuMs ?? 0) || b.rss - a.rss),
  };
}
