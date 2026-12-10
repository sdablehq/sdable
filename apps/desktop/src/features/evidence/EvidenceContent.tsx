import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { CodeView } from "../../components/ui/CodeView";
import { ImageView } from "../../components/ui/ImageView";
import { TerminalView } from "../../components/ui/TerminalView";
import { TextView } from "../../components/ui/TextView";
import { copyText } from "../../lib/clipboard";
import type { EvidenceKind, EvidenceOrigin } from "../../types/evidence";
import type { Locale } from "../../i18n/locales";
import { evidenceOriginLabel } from "./evidenceReading";
import "./EvidenceContent.scss";

function codeSource(origin: EvidenceOrigin | undefined) {
  if (origin?.type === "commitFile" || origin?.type === "worktreeFile") return { path: origin.path, startLine: origin.range.startLine };
  return { path: undefined, startLine: 1 };
}

export function EvidenceContent({ kind, content, locale, summary, origin }: {
  kind: EvidenceKind; content: string; locale: Locale;
  summary?: string | null; origin?: EvidenceOrigin | undefined;
}) {
  const zh = locale === "zh-CN";
  const [source, setSource] = useState(false);
  const [copyState, setCopyState] = useState<"copied" | "failed" | null>(null);
  useEffect(() => { setSource(false); setCopyState(null); }, [kind, content]);
  if (!content) return <p className="evidence-content__empty">{zh ? "材料内容为空" : "Evidence is empty"}</p>;
  if (kind === "image") return <div className="evidence-content evidence-content--image">
    <ImageView src={content} alt={summary ?? (zh ? "证明图片" : "Evidence image")} locale={locale} />
  </div>;
  const terminalRaw = kind === "terminal" && source;
  const code = codeSource(origin);
  async function copy() {
    try { await copyText(content, { locale, title: zh ? "复制原文" : "Copy original" }); setCopyState("copied"); }
    catch { setCopyState("failed"); }
  }
  return <div className={`evidence-content evidence-content--${kind}`}>
    {origin && <p className="evidence-content__origin">{evidenceOriginLabel(origin, locale)}</p>}
    <div className="evidence-content__controls">
      {(kind === "text" || kind === "terminal") && <span>{source ? (kind === "terminal" ? (zh ? "原始输出" : "Raw output") : (zh ? "原始内容" : "Source")) : (zh ? "完整内容" : "Full content")}</span>}
      {(kind === "text" || kind === "terminal") && <ActionButton purpose="assist" onClick={() => setSource(value => !value)}>
        {kind === "text" ? source ? (zh ? "阅读视图" : "Reading view") : (zh ? "原始内容" : "Source") : source ? (zh ? "终端视图" : "Terminal view") : (zh ? "原始输出" : "Raw output")}
      </ActionButton>}
      <ActionButton purpose="assist" onClick={() => void copy()}>{zh ? "复制原文" : "Copy original"}</ActionButton>
      {copyState && <span role="status">{copyState === "copied" ? (zh ? "已复制" : "Copied") : (zh ? "复制失败，请重试" : "Copy failed; try again")}</span>}
    </div>
    {kind === "text" && <TextView text={content} source={source} />}
    {kind === "code" && <CodeView text={content} {...(code.path ? { path: code.path } : {})} startLine={code.startLine} />}
    {kind === "terminal" && (terminalRaw
      ? <pre className="evidence-content__source" tabIndex={0}><code>{content}</code></pre>
      : <TerminalView source={{ mode: "snapshot", id: "snapshot", text: content }} label={zh ? "终端证据" : "Terminal evidence"} />)}
  </div>;
}
