import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { TerminalView } from "../../components/ui/TerminalView";
import { copyText } from "../../lib/clipboard";
import { useEffect, useRef, useState } from "react";
import type { AttemptServiceBinding, LogCursor } from "../../types/runtime";
import type { Locale } from "../../i18n/locales";
import { readAttemptServiceLogs } from "../../lib/desktop";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import { ActionButton } from "../../components/ui/ActionButton";
import "./ExecutionLogs.scss";

type Stream = { content: string; error: import("../../types/errors").AppResponse | ApplicationCommandError | null; batches: number; offset: number; generation: string };
export function ExecutionLogs({ services, locale, compact = false }: { services: AttemptServiceBinding[]; locale: Locale; compact?: boolean }) {
  const [serviceId, setServiceId] = useState(services[0]?.serviceId ?? "");
  const selected = services.find((s) => s.serviceId === serviceId) ?? services[0];
  const [streams, setStreams] = useState<Record<string, Stream>>({});
  const [search, setSearch] = useState("");
  const [paused, setPaused] = useState(false);
  const [following, setFollowing] = useState(true);
  const [pending, setPending] = useState(0);
  const pause = useRef(false);
  const cache = useRef<Record<string, Stream>>({});
  const listeners = useRef(new Map<string, Set<(text: string) => void>>());
  const subscriptions = useRef(new Map<string, (listener: (text: string) => void) => () => void>());
  const sourceKey = (source: string) => `${selected?.attemptId ?? ""}:${selected?.serviceId ?? ""}:${source}`;
  const emit = (source: string, text: string) => {
    if (!text) return;
    for (const listener of listeners.current.get(sourceKey(source)) ?? []) listener(text);
  };
  const subscribe = (source: string) => {
    const key = sourceKey(source);
    let entry = subscriptions.current.get(key);
    if (!entry) {
      entry = (listener) => {
        const set = listeners.current.get(key) ?? new Set<(text: string) => void>();
        listeners.current.set(key, set);
        set.add(listener);
        return () => { set.delete(listener); if (!set.size) listeners.current.delete(key); };
      };
      subscriptions.current.set(key, entry);
    }
    return entry;
  };
  const zh = locale === "zh-CN";
  useEffect(() => {
    let active = true;
    let timer: ReturnType<typeof setTimeout>;
    const cursors: Record<string, LogCursor> = {};
    cache.current = {}; setStreams({}); setPending(0);
    if (!selected) return;
    async function poll() {
      try {
        const batches = await readAttemptServiceLogs(selected!.projectId, selected!.attemptId, selected!.serviceId, cursors);
        if (!active || batches === null) return;
        let added = 0;
        for (const batch of batches) {
          const previous = cache.current[batch.source];
          let content = previous?.content ?? "";
          if (batch.discontinuity) content += `\n[${zh ? "轮转或截断 · 连续性缺口" : "Rotation or truncation · continuity gap"}]\n`;
          const start = content.length;
          content += batch.content;
          const appended = content.slice(start);
          const truncated = content.length > 300000;
          if (truncated) content = `[${zh ? "阅读缓存已截断" : "Reader buffer truncated"}]\n${content.slice(-250000)}`;
          if (!pause.current && !truncated) emit(batch.source, appended);
          added += batch.content.length;
          cache.current[batch.source] = { content, error: batch.error, batches: (previous?.batches ?? 0) + (batch.content ? 1 : 0), offset: batch.cursor?.offset ?? previous?.offset ?? 0, generation: batch.cursor?.generation ?? previous?.generation ?? "—" };
          if (batch.cursor && !batch.error) cursors[batch.source] = batch.cursor;
        }
        if (pause.current) {
          setPending((value) => value + added);
          setStreams((current) => Object.fromEntries(Object.entries(cache.current).map(([source, stream]) => [source, { ...(current[source] ?? { ...stream, content: "" }), error: stream.error }])));
        }
        else { setStreams({ ...cache.current }); setPending(0); }
      } catch (reason) {
        if (active) setStreams((current) => ({ ...current, reader: { content: "", error: toAppResponseError(reason, zh ? "无法读取运行日志" : "Could not read runtime logs"), batches: 0, offset: 0, generation: "—" } }));
      } finally { if (active) timer = setTimeout(() => void poll(), 1000); }
    }
    void poll();
    return () => { active = false; clearTimeout(timer); };
  }, [selected?.projectId, selected?.attemptId, selected?.serviceId, zh]);
  function togglePause() {
    pause.current = !pause.current; setPaused(pause.current);
    if (!pause.current) { setStreams({ ...cache.current }); setPending(0); }
  }
  const sources = Object.entries(streams);
  const hasMultipleLogSources = sources.filter(([source]) => source !== "reader").length > 1;
  return <section className={`execution-logs${compact ? " execution-logs--compact" : ""}`} aria-label={zh ? "运行日志" : "Runtime logs"}>
    <header><select aria-label={zh ? "日志服务" : "Log service"} value={selected?.serviceId ?? ""} onChange={(e) => setServiceId(e.target.value)}>{services.map((s) => <option key={s.serviceId} value={s.serviceId}>{s.serviceId}</option>)}</select>
      <input type="search" aria-label={zh ? "搜索日志" : "Search logs"} placeholder={zh ? "搜索日志" : "Search logs"} value={search} onChange={(e) => setSearch(e.target.value)} />
      <ActionButton purpose="assist" onClick={togglePause}>{paused ? (zh ? `继续 · ${pending} 新字符` : `Resume · ${pending} new characters`) : (zh ? "暂停" : "Pause")}</ActionButton>
      <label><input type="checkbox" checked={following} onChange={(e) => setFollowing(e.target.checked)} />{zh ? "跟随底部" : "Follow tail"}</label>
      <ActionButton purpose="assist" onClick={() => void copyText(sources.map(([source, stream]) => `[${source}]\n${stream.content}`).join("\n"), { locale, title: zh ? "复制日志" : "Copy logs" }).catch(() => undefined)}>{zh ? "复制" : "Copy"}</ActionButton>
    </header>
    {!compact && selected && <small>{selected.attemptId}{hasMultipleLogSources && (zh ? " · 各来源独立排序" : " · Each source is ordered separately")}</small>}
    <div className="execution-logs__viewport">
      {!selected && <p>{zh ? "当前 Attempt 没有服务" : "No services for this Attempt"}</p>}
      {selected && sources.length === 0 && <p>{zh ? "暂无日志" : "No logs yet"}</p>}
      {sources.map(([source, stream]) => <section key={source}>{(!compact || sources.length > 1) && <h4>{source}{!compact && <> · {stream.batches} {zh ? "批" : "batches"} · {stream.generation}:{stream.offset}</>}</h4>}{stream.error && <ErrorProjection error={stream.error} compact />}
        {source !== "reader" && <TerminalView source={{ mode: "live", id: sourceKey(source), initialText: stream.content, subscribe: subscribe(source) }}
          follow={following && !paused} search={search} compact={compact} label={`${source} ${zh ? "运行日志" : "runtime log"}`} />}</section>)}
    </div>
  </section>;
}
