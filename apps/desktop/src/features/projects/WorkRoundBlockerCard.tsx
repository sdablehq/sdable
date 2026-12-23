import { useLayoutEffect, useRef, useState, type RefObject } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { BlockerHistory, BlockerTime } from "../../components/ui/BlockerHistory";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { MarkdownView } from "../../components/ui/MarkdownView";
import { LightbulbIcon, PersonIcon } from "../../components/ui/icons";
import type { RuntimeWorkRoundBlocker, WorkRoundBlockerDecision } from "../../lib/workRoundBlockers";
import { locales, type Locale } from "../../i18n/locales";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import "./workRoundBlockerPanel.scss";

export function BlockerCard({ item, locale, projectId, cardRef, save }: {
  item: RuntimeWorkRoundBlocker; locale: Locale; projectId?: string | undefined;
  cardRef?: RefObject<HTMLElement | null> | undefined;
  save: (command: string, decision: WorkRoundBlockerDecision) => Promise<void>;
}) {
  const [resolution, setResolution] = useState("");
  useUnsavedDraft(projectId, "work-round-blocker-resolution", item.actionable && Boolean(resolution.trim()));
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<unknown>(null);
  const row = useRef<HTMLElement>(null);
  const summary = useRef<HTMLElement>(null);
  const restoreFocus = useRef(false);
  useLayoutEffect(() => {
    if (item.decision && restoreFocus.current) {
      restoreFocus.current = false;
      if (document.activeElement === document.body) summary.current?.focus({ preventScroll: true });
    }
  }, [item.decision]);
  const request = useRef<{ command: string; decision: WorkRoundBlockerDecision } | null>(null);
  const zh = locale === "zh-CN";
  async function decide(decision: WorkRoundBlockerDecision) {
    if (busy) return;
    const prior = request.current;
    const same = prior?.decision.kind === decision.kind && (decision.kind === "ignored" ||
      (prior.decision.kind === "handled" && prior.decision.resolution === decision.resolution));
    const command = same && prior ? prior.command : crypto.randomUUID();
    request.current = { command, decision };
    restoreFocus.current = row.current?.contains(document.activeElement) ?? false;
    setBusy(true);
    try { await save(command, decision); setError(null); setResolution(""); }
    catch (cause) { restoreFocus.current = false; setError(cause); }
    finally { setBusy(false); }
  }
  const pending = item.actionable;
  const status = item.decision?.kind === "handled" ? (zh ? "已答复" : "Answered")
    : item.decision?.kind === "ignored" ? (zh ? "已忽略，未作答" : "Ignored without answering")
    : locales[locale].workRoundBlockerPending;
  const explanation = item.content.explanation.trim();
  const breakAt = pending && !/^(?:[#>]|[-*+] |\d+[.)] | {4}|[`~]{3})/.test(explanation)
    ? explanation.search(/\r?\n[ \t]*\r?\n/) : -1;
  const time = <BlockerTime at={item.turnStartedAtMs} locale={locale} />;
  const detail = <div className="work-round-blocker__detail">
    <div className="work-round-blocker__problem" role="group" aria-label={zh ? "阻塞问题" : "Blocker explanation"}>
      <MarkdownView content={breakAt < 0 ? explanation : explanation.slice(0, breakAt)} />
      {breakAt >= 0 && <details>
        <summary>{zh ? "更多背景" : "More context"}</summary>
        <MarkdownView content={explanation.slice(breakAt).trimStart()} />
      </details>}
    </div>
    <div className="work-round-blocker__response">
      <div className="work-round-blocker__action" role="group" aria-label={zh ? "需执行或答复的事项" : "Requested action"}>
        <LightbulbIcon size={14} aria-hidden />
        <MarkdownView content={item.content.humanAction} />
      </div>
      {item.decision?.kind === "handled" &&
        <div className="work-round-blocker__answer" role="group" aria-label={zh ? "已保存的答复" : "Saved response"}>
          <PersonIcon aria-hidden />
          <div>{item.decision.resolution}</div>
        </div>}
      {error != null && <ErrorProjection error={error} locale={locale} />}
      {pending && <>
        <textarea aria-label={zh ? "答复" : "Response"} value={resolution} maxLength={4000}
          onChange={event => setResolution(event.target.value)} disabled={busy} />
        <div className="work-round-blocker__actions">
          <ActionButton purpose="assist" disabled={busy} onClick={() => void decide({ kind: "ignored" })}>{zh ? "忽略" : "Ignore"}</ActionButton>
          <ActionButton purpose="advance" disabled={busy || !resolution.trim()}
            onClick={() => void decide({ kind: "handled", resolution })}>{zh ? "提交答复" : "Submit response"}</ActionButton>
        </div>
      </>}
    </div>
  </div>;
  return <article className="interaction-blocker-card work-round-blocker" tabIndex={-1} aria-label={item.content.title}
    ref={element => {
      row.current = element;
      if (cardRef) cardRef.current = element;
    }}>
    {item.decision ? <BlockerHistory summaryRef={summary} title={item.content.title} status={status} time={time}>
      {detail}
    </BlockerHistory> : <>
      <header className="work-round-blocker__heading">
        <div className="work-round-blocker__heading-title"><h4 title={item.content.title}>{item.content.title}</h4>{time}</div>
        <span className="work-round-blocker__status">{status}</span>
      </header>
      {detail}
    </>}
  </article>;
}
