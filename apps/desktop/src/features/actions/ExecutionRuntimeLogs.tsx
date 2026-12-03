import { useEffect, useMemo, useState } from "react";
import type { ActionExecution } from "../../types/action";
import type { Locale } from "../../i18n/locales";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { readAttemptServiceCatalog, retainAttemptServiceCatalog } from "../../state/project/runtimeReads";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ExecutionLogs } from "../projects/ExecutionLogs";
import "./ExecutionRuntimeLogs.scss";

const copy = {
  "zh-CN": { title: "当前运行日志（Attempt / Service 归属）", loading: "正在读取服务…", empty: "当前 Attempt 没有服务", retry: "重试读取" },
  "en-US": { title: "Current runtime logs (Attempt / Service scope)", loading: "Reading services…", empty: "No services for this Attempt", retry: "Retry read" },
} as const;

export function ExecutionRuntimeLogs({ projectId, attemptId, status, locale }: { projectId: string; attemptId: string; status: ActionExecution["status"]; locale: Locale }) {
  const [open, setOpen] = useState(false);
  const [readKey, setReadKey] = useState(0);
  const scope = useProjectScope(projectId);
  const bindings = useStore(scope.store, state => state.facts.attemptServices);
  const services = useMemo(() => bindings.filter(binding => binding.projectId === projectId && binding.attemptId === attemptId), [bindings, projectId, attemptId]);
  const { loading, loaded, error } = useStore(scope.store, state => state.runtime.serviceCatalog);
  const c = copy[locale];
  useEffect(() => {
    if (!open) return;
    const release = retainAttemptServiceCatalog(scope);
    let active = true; let timer: ReturnType<typeof setTimeout> | undefined;
    async function read() {
      try { await readAttemptServiceCatalog(scope); }
      catch { return; }
      if (active && status === "active") timer = setTimeout(() => void read(), 1000);
    }
    void read();
    return () => { active = false; if (timer) clearTimeout(timer); release(); };
  }, [open, readKey, scope, attemptId, status]);
  return <section className="execution-runtime-logs"><button type="button" aria-expanded={open} onClick={() => setOpen(!open)}>{c.title}</button>{open && <div>
    {loading && <p role="status">{c.loading}</p>}
    {error != null && <><ErrorProjection error={error} locale={locale} compact /><ActionButton purpose="assist" onClick={() => setReadKey((value) => value + 1)}>{c.retry}</ActionButton></>}
    {services.length > 0 && <ExecutionLogs services={services} locale={locale} compact />}
    {loaded && services.length === 0 && error == null && <p>{c.empty}</p>}
  </div>}</section>;
}
