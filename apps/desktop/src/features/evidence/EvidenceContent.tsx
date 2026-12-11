import { useEffect, useState } from "react";
import { IconButton } from "../../components/ui/IconButton";
import { CopyIcon } from "../../components/ui/icons";
import { CodeView } from "../../components/ui/CodeView";
import { CopyCommitButton } from "../../components/ui/CopyCommitButton";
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
  const [copyState, setCopyState] = useState<"copied" | "failed" | null>(null);
  useEffect(() => { setCopyState(null); }, [kind, content]);
  if (!content) return <p className="evidence-content__empty">{zh ? "材料内容为空" : "Evidence is empty"}</p>;
  if (kind === "image") return <div className="evidence-content evidence-content--image">
    <ImageView src={content} alt={summary ?? (zh ? "证明图片" : "Evidence image")} locale={locale} />
  </div>;
  const code = codeSource(origin);
  async function copy() {
    try { await copyText(content, { locale, title: zh ? "复制原文" : "Copy original" }); setCopyState("copied"); }
    catch { setCopyState("failed"); }
  }
  return <div className={`evidence-content evidence-content--${kind}`}>
    {origin && <p className="evidence-content__origin">{evidenceOriginLabel(origin, locale)}{origin.type === "commitFile" && <CopyCommitButton commit={origin.commit} locale={locale} />}</p>}
    <div className="evidence-content__bar">
      {copyState && <span role="status">{copyState === "copied" ? (zh ? "已复制" : "Copied") : (zh ? "复制失败，请重试" : "Copy failed; try again")}</span>}
      <IconButton purpose="assist" className="evidence-content__copy" label={zh ? "复制原文" : "Copy original"} onClick={() => void copy()}>
        <CopyIcon size={14} aria-hidden="true" />
      </IconButton>
    </div>
    {kind === "text" && <TextView text={content} />}
    {kind === "code" && <CodeView text={content} {...(code.path ? { path: code.path } : {})} startLine={code.startLine} />}
    {kind === "terminal" && <TerminalView source={{ mode: "snapshot", id: "snapshot", text: content }} label={zh ? "终端证据" : "Terminal evidence"} />}
  </div>;
}
