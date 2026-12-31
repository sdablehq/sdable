import { ActionButton } from "../../../components/ui/ActionButton";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { Dialog, DialogCloseButton } from "../../../components/ui/Dialog";
import { ErrorCopyButton } from "../../../components/ui/ErrorCopyButton";
import { copyText } from "../../../lib/clipboard";
import { invoke } from "../../../lib/desktopInvoke";
import type { AgentSession } from "../../../types/session";
import {
  bytes,
  clock,
  groupKey,
  identity,
  interval,
  label,
  measure,
  observe,
  readInventory,
  type Inventory,
  percent,
  total,
  type Group,
  type Load,
  type Machine,
  type Row,
  type Sweep,
} from "./model";
import { rates, retain } from "./history";
import { ResourceHistory } from "./ResourceHistory";
import { WorkspaceSpace } from "./WorkspaceSpace";
import "./resources.scss";

type Props = {
  project: string;
  zh: boolean;
  sessions: AgentSession[];
  locateProject: (g: Group) => void;
  openChange: (id: string) => void;
  openSession: (session: AgentSession) => void;
};
function useVisible() {
  const [visible, set] = useState(!document.hidden);
  useEffect(() => {
    const sync = () => set(!document.hidden);
    document.addEventListener("visibilitychange", sync);
    return () => document.removeEventListener("visibilitychange", sync);
  }, []);
  return visible;
}
function useSamples(enabled: boolean, refresh: number, delay: number) {
  const [data, set] = useState<Sweep>();
  const [error, fail] = useState<unknown>();
  const [busy, waiting] = useState(false);
  const [failures, count] = useState(0);
  const retry = useRef(0);
  useEffect(() => {
    if (!enabled) {
      set(undefined);
      fail(undefined);
      waiting(false);
      return;
    }
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function run() {
      waiting(true);
      try {
        const sample = await observe();
        if (!live) return;
        retain(sample);
        set(sample);
        fail(undefined);
        retry.current = 0;
      } catch (reason) {
        if (!live) return;
        fail(reason);
        retry.current++;
      } finally {
        if (live) {
          waiting(false);
          count(retry.current);
          if (retry.current < 5) timer = setTimeout(() => void run(), delay * Math.min(8, 2 ** retry.current));
        }
      }
    }
    retry.current = 0;
    void run();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [enabled, refresh, delay]);
  return { data, error, busy, failures };
}

function useInventory(active: boolean, refresh: number) {
  const [list, set] = useState<Inventory & { at: number }>();
  const [error, fail] = useState<unknown>();
  useEffect(() => {
    if (!active) {
      set(undefined);
      fail(undefined);
      return;
    }
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function read() {
      try {
        const value = await readInventory();
        if (live) {
          set({ ...value, at: Date.now() });
          fail(undefined);
        }
      } catch (error) {
        if (live) fail(error);
      } finally {
        if (live) timer = setTimeout(() => void read(), 5000);
      }
    }
    void read();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [active, refresh]);
  return { list, error };
}
function Problems({ data }: { data: Inventory }) {
  return (
    <>
      {data.problems.map(({ project, failure }, i) => (
        <p key={i} role="alert">
          {project}
          <ErrorCopyButton error={failure} />
        </p>
      ))}
    </>
  );
}
function Host({ load, zh }: { load: Load; zh: boolean }) {
  const { machine: m } = load;
  const disk = load.volume;
  const status = (v?: boolean) => (v == null ? "—" : v ? (zh ? "是" : "Yes") : zh ? "否" : "No");
  const level = (v: Load["memory"]) =>
    v.missed ? "—" : zh ? { normal: "正常", elevated: "升高", severe: "严重" }[v.level] : v.level;
  return (
    <>
      <div className="rm-host">
        <div>
          CPU · {m.cores} {zh ? "核" : "cores"}
          <strong>{percent(load.cpu)}</strong>
          <small>
            {zh ? "等待压力" : "Queue"} · {level(load.queue)}
          </small>
        </div>
        <div>
          {zh ? "可用内存估计" : "Available memory"}
          <strong>{bytes(m.available)}</strong>
          <small>
            {zh ? "内存压力" : "Pressure"} · {level(load.memory)}
          </small>
        </div>
        <div>
          {zh ? "紧张度最高卷可用" : "Tightest volume free"}
          <strong>{bytes(disk?.free)}</strong>
          <small>
            {zh ? "空间压力" : "Storage pressure"} · {level(load.disk)}
          </small>
        </div>
      </div>
      <details>
        <summary>
          {zh ? "主机、供电与磁盘" : "System, power and disks"} · {clock(m.at)}
        </summary>
        <p>
          {zh ? "内存总量 / 空闲 / 空闲与非活跃页" : "Memory total / free / free + inactive"} · {bytes(m.memory)} /{" "}
          {bytes(m.free)} / {bytes(m.available)}
        </p>
        <p>
          {zh ? "一分钟负载" : "1 min load"} · {m.load?.toFixed(2) ?? "—"}　
          {zh ? "I/O 等待、限速与睡眠状态不可用" : "I/O pressure, speed limit and sleep state unavailable"}
        </p>
        <p>
          {zh ? "电池供电" : "On battery"} · {status(m.battery)}　{zh ? "低电量模式" : "Low power"} · {status(m.lowPower)}　
          {zh ? "锁屏" : "Locked"} · {status(m.locked)}　{zh ? "空闲" : "Idle"} · {m.idle?.toFixed(0) ?? "—"} s　
          {zh ? "热状态" : "Thermal"} ·{" "}
          {(zh ? ["正常", "轻度", "严重", "临界"] : ["Normal", "Fair", "Serious", "Critical"])[m.thermal] ?? "—"}
        </p>
        {m.volumes.map((v, i) => (
          <p key={i}>
            {[v.app && (zh ? "数据卷" : "Data"), v.work && (zh ? "工作卷" : "Workspace")].filter(Boolean).join(" / ") ||
              (zh ? "本地卷 " : "Local disk ") + (i + 1)}{" "}
            · {bytes(v.total - v.free)} / {bytes(v.total)} · {percent(1 - v.free / v.total)} · {bytes(v.free)}{" "}
            {zh ? "可用" : "free"}
          </p>
        ))}
      </details>
    </>
  );
}

function Values({ rows }: { rows: Row[] }) {
  return (
    <span>
      {percent(total(rows, "cpu"))}　{bytes(total(rows, "rss"))}
    </span>
  );
}
function Tree({ rows, sweep, zh }: { rows: Row[]; sweep: Sweep; zh: boolean }) {
  const { rates: flow } = rates(sweep);
  const ids = new Map(rows.map((r) => [r.pid, r]));
  const children = new Map<number, Row[]>();
  for (const row of rows) {
    const parent = ids.get(row.parent);
    const id = parent && parent.birth <= row.birth && parent.pid !== row.pid ? parent.pid : 0;
    children.set(id, [...(children.get(id) ?? []), row]);
  }
  function branch(row: Row): ReactNode {
    const value = flow.get(identity(row));
    return (
      <details className="rm-branch" key={identity(row)}>
        <summary>
          <span>
            {row.name} · {row.pid}
          </span>
          <Values rows={[row]} />
        </summary>
        <small>
          {zh ? "启动" : "Started"} · {clock(row.birth / 1000)}　CPU ·{" "}
          {row.cpuMs == null ? "—" : (row.cpuMs / 1000).toFixed(2) + " s"}　↓ {bytes(row.read)} · {bytes(value?.read)}/s　↑{" "}
          {bytes(row.write)} · {bytes(value?.write)}/s
        </small>
        {children.get(row.pid)?.map(branch)}
      </details>
    );
  }
  return <>{children.get(0)?.map(branch)}</>;
}
type Choice = "rss" | "cpu" | "name";
function Work({
  sweep,
  props,
  close,
  alert,
}: {
  sweep: Sweep;
  props: Props;
  close: () => void;
  alert: "cpu" | "footprint" | undefined;
}) {
  const { zh, project, sessions } = props;
  const [sort, choose] = useState<Choice>("rss");
  const { rates: flow, started, ended } = rates(sweep);
  const [subset, select] = useState(false);
  const rows = subset ? sweep.rows.filter((p) => p.descendant) : sweep.rows;
  const find = (g: Group) => sessions.find((s) => s.id === g.session && s.projectId === g.project);
  const items = sweep.groups.map((g, i) => ({
    g,
    name: find(g)?.title || label(g),
    rows: rows.filter((p) => p.owner === i),
  }));
  type Unit = { name: string; rows: Row[] };
  function order(a: Unit, b: Unit) {
    return sort === "name" ? a.name.localeCompare(b.name) : (total(b.rows, sort) ?? -1) - (total(a.rows, sort) ?? -1);
  }
  const projects = [...new Set(items.map((it) => it.g.project))]
    .map((id) => {
      const list = items.filter((it) => it.g.project === id).sort(order);
      return {
        id,
        name: list.find((it) => it.g.projectName)?.g.projectName || id || (zh ? "共享或未绑定" : "Shared or unbound"),
        list,
        rows: list.flatMap((it) => it.rows),
      };
    })
    .sort(order);
  const other = [
    { name: zh ? "应用主进程" : "Application host", rows: rows.filter((p) => p.kind === "host") },
    { name: zh ? "共享进程" : "Shared processes", rows: rows.filter((p) => p.kind === "shared") },
    { name: zh ? "未归属的应用子进程" : "Unassigned children", rows: rows.filter((p) => p.kind === "unassigned") },
  ];
  const heavy = alert
    ? items
        .filter((i) => i.g.kind === "agent" && (total(i.rows, alert) ?? 0) > 0)
        .sort((a, b) => (total(b.rows, alert) ?? 0) - (total(a.rows, alert) ?? 0))
        .slice(0, 3)
    : [];
  const rate = (kind: "read" | "write", group = rows) => {
    const values = group.map((row) => flow.get(identity(row))?.[kind]);
    return !values.length || values.some((v) => v === undefined)
      ? "—"
      : bytes(values.reduce<number>((n, v) => n + (v ?? 0), 0));
  };
  const sources = [
    ...other,
    ...(["preview", "agent"] as const).map((kind) => ({
      name: kind === "preview" ? "Preview" : "Agent",
      rows: items.filter((i) => i.g.kind === kind).flatMap((i) => i.rows),
    })),
  ];
  function aggregate(group: Row[]) {
    return (
      <span>
        × {group.length || "—"}　<Values rows={group} />
        　↓ {rate("read", group)}/s　↑ {rate("write", group)}/s
      </span>
    );
  }
  return (
    <>
      <div className="rm-controls">
        <button type="button" aria-pressed={subset} onClick={() => select(!subset)}>
          {zh ? "仅子进程" : "Children only"}
        </button>
        <strong>
          {rows.length} {zh ? "个进程" : "processes"} · <Values rows={rows} />
        </strong>
        <span>
          ↓ {rate("read")}/s　↑ {rate("write")}/s
        </span>
      </div>
      <p>
        {zh
          ? "100% 代表一个核。进程 RSS 可能重复包含共享页，不含容器内部。— 表示未测。"
          : "100% = one core. RSS can count shared pages more than once. Container internals excluded. — means unmeasured."}
      </p>
      <div className="rm-controls">
        <small>{zh ? "排序" : "Sort by"}</small>
        {(
          [
            ["name", zh ? "名称" : "Name"],
            ["cpu", "CPU"],
            ["rss", "RSS"],
          ] as const
        ).map(([id, text]) => (
          <button key={id} type="button" aria-pressed={sort === id} onClick={() => choose(id)}>
            {text}
          </button>
        ))}
        <small>
          {zh ? "本轮新增 / 消失" : "New / disappeared"} · {started ?? "—"} / {ended ?? "—"}
        </small>
      </div>
      <details>
        <summary>{zh ? "按来源汇总" : "By source"}</summary>
        {sources.map((g) => (
          <div key={g.name} className="rm-axis">
            <span>{g.name}</span>
            {aggregate(g.rows)}
          </div>
        ))}
      </details>
      {!!heavy.length && (
        <p>
          ▲ {zh ? "高占用 Agent" : "Top agents"} · {alert?.toUpperCase()} · {heavy.map((i) => i.name).join(" / ")}
        </p>
      )}
      {projects.map((p) => (
        <details key={p.id ?? "unbound"} open>
          <summary>
            <strong>{p.name}</strong>
            {aggregate(p.rows)}
          </summary>
          {p.list.map((it) => {
            const { g } = it;
            const session = find(g);
            const change = g.change;
            const jump =
              g.project !== project
                ? g.project && (change || g.session)
                  ? () => props.locateProject(g)
                  : undefined
                : change
                  ? () => props.openChange(change)
                  : session
                    ? () => props.openSession(session)
                    : undefined;
            return (
              <details key={groupKey(g)} className="rm-branch">
                <summary>
                  <span>
                    {heavy.includes(it) && "▲ "}
                    {g.kind === "preview" ? (zh ? "工作区" : "Workspace") : "Agent"}
                    {it.name !== "Agent" && ` · ${it.name}`}
                    {g.partial && (zh ? " · 部分不可用" : " · Partial")}
                    {g.shared && (zh ? " · 含共享" : " · Shared")}
                  </span>
                  {aggregate(it.rows)}
                </summary>
                <div className="rm-controls">
                  {jump && (
                    <ActionButton purpose="assist"
                      type="button"
                      onClick={() => {
                        close();
                        jump();
                      }}
                    >
                      {g.project !== project
                        ? zh
                          ? "返回项目列表定位"
                          : "Locate via Projects"
                        : zh
                          ? "打开工作"
                          : "Open work"}
                    </ActionButton>
                  )}
                  <ActionButton purpose="assist"
                    type="button"
                    onClick={() => void copyText(g.attempt ?? g.session ?? g.generation ?? "").catch(() => {})}
                  >
                    {zh ? "复制标识" : "Copy ID"}
                  </ActionButton>
                  {g.diagnostics?.map((d, i) => (
                    <ErrorCopyButton key={i} error={d} />
                  ))}
                </div>
                <small>
                  {g.attempt ?? g.session ?? "—"} · {g.generation ?? (zh ? "未观察到运行代次" : "No observed generation")}
                </small>
                <Tree rows={it.rows} sweep={sweep} zh={zh} />
              </details>
            );
          })}
        </details>
      ))}
      {!items.length && <p>{zh ? "暂无受管工作" : "No managed work"}</p>}
      {other
        .filter((g) => g.rows.length)
        .map((g) => (
          <details key={g.name}>
            <summary>
              <strong>{g.name}</strong>
              {aggregate(g.rows)}
            </summary>
            <Tree rows={g.rows} sweep={sweep} zh={zh} />
          </details>
        ))}
      <details>
        <summary>{zh ? "运行日志的逻辑读写" : "Runtime log operations"}</summary>
        {(["read", "write"] as const).map((k) => {
          const m = sweep.logical[k];
          return (
            <p key={k}>
              {k === "read" ? "↓" : "↑"} {bytes(m.bytes)} · × {m.count} · {(m.micros / 1000).toFixed(1)} ms
            </p>
          );
        })}
      </details>
    </>
  );
}

type Muted = Record<string, { since?: number; until?: number }>;
const muteKey = "sdable.local.resource-pressure";
let lastLoad: Load | undefined;
let localMuted: Muted = {};
function readMuted(): Muted {
  try {
    return JSON.parse(localStorage.getItem(muteKey) ?? "null") ?? localMuted;
  } catch {
    return localMuted;
  }
}
export function ResourceMonitor(props: Props) {
  const { zh } = props;
  const [open, show] = useState(false);
  const [tab, select] = useState(0);
  const [load, setLoad] = useState<Load>();
  const [hostError, hostFail] = useState<unknown>();
  const [refresh, again] = useState(0);
  const [muted, mute] = useState<Muted>(readMuted);
  const [copied, setCopied] = useState("");
  const visible = useVisible();
  useEffect(() => {
    if (!visible) return;
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    async function poll() {
      try {
        const m = await invoke<Machine>("read_machine_load", {}, { reportFailure: false });
        if (live) {
          lastLoad = measure(m, lastLoad);
          setLoad(lastLoad);
          hostFail(undefined);
        }
      } catch (error) {
        if (live) {
          hostFail(error);
          setLoad(undefined);
        }
      } finally {
        if (live) timer = setTimeout(() => void poll(), 5000);
      }
    }
    void poll();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [visible, refresh]);
  const delay = interval(load?.machine);
  const pressured = load && !load.memory.missed && load.memory.level !== "normal";
  const { data, error, busy, failures } = useSamples(visible && (open || !!pressured), refresh, open ? delay : 15000);
  const inventory = useInventory(visible && open && (tab === 2 || error != null), refresh);
  const list = inventory.list ?? data;
  const title = zh ? "本机资源" : "Local resources";
  const memory =
    pressured && error == null && (data?.rows.reduce((sum, row) => sum + (row.footprint ?? 0), 0) ?? 0) > 8 * 1024 ** 3;
  const warnings = load
    ? [
        { alarm: load.disk, kind: "disk", name: zh ? "空间不足" : "Low storage", active: load.disk.level !== "normal" },
        { alarm: load.queue, kind: "cpu", name: zh ? "CPU 等待" : "CPU queue", active: load.queue.level === "severe" },
        { alarm: load.memory, kind: "memory", name: zh ? "内存压力" : "Memory pressure", active: memory },
      ].filter((w) => w.active && !w.alarm.missed)
    : [];
  const active = warnings.filter((w) => muted[w.kind]?.since !== w.alarm.since && (muted[w.kind]?.until ?? 0) < Date.now());
  const alert = active.length > 0;
  const names = active.map((w) => w.name).join(" · ");
  function dismiss(until?: number) {
    const next = { ...muted };
    for (const w of active) next[w.kind] = until ? { until } : { since: w.alarm.since };
    localMuted = next;
    try {
      localStorage.setItem(muteKey, JSON.stringify(next));
    } catch {
      /* Window state survives project changes. */
    }
    mute(next);
  }
  const now = Date.now();
  async function copy(json: boolean) {
    if (!data) return;
    const lines = data.groups
      .map((g, i) => ({ name: label(g), rows: data.rows.filter((r) => r.owner === i) }))
      .sort((a, b) => (total(b.rows, "rss") ?? 0) - (total(a.rows, "rss") ?? 0));
    const text = [
      clock(data.at),
      `Host CPU ${percent(load?.cpu)} · ${bytes(load?.machine.available)} available`,
      `RSS ${bytes(total(data.rows, "rss"))} · CPU ${percent(total(data.rows, "cpu"))}`,
      ...lines.slice(0, 10).map((l) => `${l.name} · ${bytes(total(l.rows, "rss"))} · ${percent(total(l.rows, "cpu"))}`),
      lines.length > 10 ? "+" + (lines.length - 10) : "",
    ].join("\n");
    try {
      await copyText(
        json
          ? JSON.stringify(
              { load, data },
              (key, value) => (key === "diagnostics" || key === "problems" ? undefined : value),
              2,
            )
          : text,
      );
      setCopied(zh ? "已复制" : "Copied");
    } catch {
      setCopied(zh ? "复制失败" : "Copy failed");
    }
  }
  return (
    <>
      <button
        type="button"
        className="desk-utility"
        title={alert ? names : title}
        aria-label={title}
        data-update={alert || undefined}
        onClick={() => {
          show(true);
          setCopied("");
        }}
      >
        <svg
          width="19"
          height="19"
          viewBox="0 0 20 20"
          fill="none"
          stroke="currentColor"
          strokeWidth="1.6"
          strokeLinecap="round"
          strokeLinejoin="round"
          aria-hidden="true"
        >
          <path d="M1 11h4l3-8 4 14 3-9 2 3h2" />
        </svg>
      </button>
      {open && (
        <Dialog className="resource-monitor" labelledBy="resource-title" onClose={() => show(false)}>
          <section className="rm-panel">
            <header>
              <h2 id="resource-title">{title}</h2>
              <ActionButton purpose="assist" type="button" busy={busy} onClick={() => again((n) => n + 1)}>
                {error || hostError ? (zh ? "重试" : "Retry") : zh ? "刷新" : "Refresh"}
              </ActionButton>
              <DialogCloseButton label={zh ? "关闭" : "Close"} onClick={() => show(false)} />
            </header>
            <div className="rm-scroll">
              {load && <Host load={load} zh={zh} />}
              {hostError != null && (
                <p role="alert">
                  {zh ? "主机数据不可用" : "Host unavailable"}
                  <ErrorCopyButton error={hostError} />
                </p>
              )}
              {alert && (
                <div className="rm-controls rm-alert">
                  <strong>{names}</strong>
                  <ActionButton purpose="assist" type="button" onClick={() => dismiss()}>
                    {zh ? "缓解前隐藏" : "Until clear"}
                  </ActionButton>
                  <ActionButton purpose="assist" type="button" onClick={() => dismiss(now + 3600000)}>
                    {zh ? "一小时" : "One hour"}
                  </ActionButton>
                  <ActionButton purpose="assist"
                    type="button"
                    onClick={() => {
                      const d = new Date();
                      d.setDate(d.getDate() + 1);
                      d.setHours(8, 0, 0, 0);
                      dismiss(d.getTime());
                    }}
                  >
                    {zh ? "明早" : "Tomorrow"}
                  </ActionButton>
                </div>
              )}
              <nav className="rm-controls">
                {(zh ? ["工作与进程", "近期变化", "工作区占用"] : ["Work and processes", "History", "Workspaces"]).map(
                  (name, i) => (
                    <button type="button" key={i} aria-pressed={tab === i} onClick={() => select(i)}>
                      {name}
                    </button>
                  ),
                )}
              </nav>
              {error != null && (
                <p role="alert">
                  {zh ? "进程采样失败" : "Process sampling failed"} · {failures}{" "}
                  {failures >= 5 && (zh ? " · 已暂停" : " · Paused")}
                  <ErrorCopyButton error={error} />
                </p>
              )}
              {!data && busy && <p>{zh ? "正在采样…" : "Sampling…"}</p>}
              {data && (
                <details className="rm-sampling" open={!!(error || data.missed || data.limited || data.failures)}>
                  <summary>{zh ? "采样状态" : "Sampling"} · {clock(data.at)} · {data.duration} ms</summary>
                  <p>
                  {error != null && (zh ? "上次成功 · " : "Last success · ")}
                  {delay / 1000} s {zh ? "间隔" : "interval"} ·{" "}
                  {zh ? "保留 / 扫描" : "Retained / scanned"} {data.rows.length}/{data.scanned} ·{" "}
                  {zh ? "身份缺失 / 计量受限 / 归属失败" : "Missing identity / limited counters / owner errors"}{" "}
                  {data.missed}/{data.limited}/{data.failures}
                  </p>
                </details>
              )}
              {inventory.error != null && (
                <p role="alert">
                  {zh ? "清单读取失败" : "Inventory unavailable"}
                  <ErrorCopyButton error={inventory.error} />
                </p>
              )}
              {list && <Problems data={list} />}
              {(error != null || tab === 2) && list && (
                <p>
                  {inventory.list && inventory.error == null
                    ? zh
                      ? "工作清单"
                      : "Inventory"
                    : zh
                      ? "上次清单"
                      : "Last inventory"}{" "}
                  · {clock(list.at)}
                </p>
              )}
              {tab === 0 &&
                error != null &&
                list &&
                list.groups.map((g) => (
                  <div className="rm-controls" key={groupKey(g)}>
                    {g.projectName || g.project} · {label(g)} · {g.attempt || g.session || g.generation} ·{" "}
                    {zh ? "未测" : "Unmeasured"}
                    <ActionButton purpose="assist"
                      type="button"
                      onClick={() => void copyText(g.attempt ?? g.session ?? g.generation ?? "").catch(() => {})}
                    >
                      {zh ? "复制标识" : "Copy ID"}
                    </ActionButton>
                  </div>
                ))}
              {tab === 0 && data && error == null && (
                <Work
                  sweep={data}
                  props={props}
                  close={() => show(false)}
                  alert={load?.queue.level === "severe" ? "cpu" : memory ? "footprint" : undefined}
                />
              )}
              {tab === 1 && <ResourceHistory zh={zh} now={now} />}
              {tab === 2 && list && <WorkspaceSpace groups={list.groups} zh={zh} />}
            </div>
            <footer className="rm-controls">
              <span role="status">{copied}</span>
              <ActionButton purpose="assist" type="button" disabled={!data || error != null} onClick={() => void copy(false)}>
                {zh ? "复制摘要" : "Copy summary"}
              </ActionButton>
              <ActionButton purpose="assist" type="button" disabled={!data || error != null} onClick={() => void copy(true)}>
                {zh ? "复制 JSON" : "Copy JSON"}
              </ActionButton>
            </footer>
          </section>
        </Dialog>
      )}
    </>
  );
}
