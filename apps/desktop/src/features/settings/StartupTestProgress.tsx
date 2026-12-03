import { useLayoutEffect, useRef } from "react";
import { locales, type Translation } from "../../i18n/locales";
import type { ProjectStartupTestRun } from "../../types/runtime";
import { ProgressSteps } from "../../components/ui/ProgressSteps";
import { startupTestProgressNodes } from "./startupTestProgressNodes";

function TestLog({ text }: { text: string }) {
  const viewport = useRef<HTMLPreElement>(null);
  const following = useRef(true);
  useLayoutEffect(() => {
    if (following.current && viewport.current) viewport.current.scrollTop = viewport.current.scrollHeight;
  }, [text]);
  return <pre ref={viewport} className="startup-test__logs" tabIndex={0} onScroll={event => {
    const el = event.currentTarget;
    following.current = el.scrollHeight - el.scrollTop - el.clientHeight <= 2;
  }}>{text}</pre>;
}

export function StartupTestProgress({ run, running, t }: { run: ProjectStartupTestRun; running: boolean; t: Translation }) {
  const items = startupTestProgressNodes(run, running, t, (id, text) =>
    <section aria-label={t.workspaceTestLogs}><TestLog key={`${run.id}:${id}`} text={text || t.workspaceTestNoLogs} /></section>);
  return <ProgressSteps identity={run.id} items={items} locale={t === locales["en-US"] ? "en-US" : "zh-CN"}
    label={t.startupTestMajorNodes} orientation="horizontal" className="startup-test__progress" />;
}
