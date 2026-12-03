import { useState } from "react";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { IconButton } from "../../components/ui/IconButton";
import { CloseIcon } from "../../components/ui/icons";
import type { Locale } from "../../i18n/locales";
import { dismissTurnError, readTurnErrorDismissed } from "../../state/workspace/turnErrorPreferences";

export function TurnErrorCard({ projectId, sessionId, turnId, error, locale, onDismissFocus }: { projectId: string; sessionId: string; turnId: string; error: string; locale: Locale; onDismissFocus: () => void }) {
  const [initial] = useState(() => {
    try { return { dismissed: readTurnErrorDismissed(projectId, sessionId, turnId), failed: false }; }
    catch { return { dismissed: false, failed: true }; }
  });
  const [dismissed, setDismissed] = useState(initial.dismissed);
  const [failure, setFailure] = useState<"read" | "write" | null>(initial.failed ? "read" : null);
  const zh = locale === "zh-CN";
  if (dismissed && !failure) return null;
  return <div className="assistant-turn-error">
    {!dismissed && <div className="turn-error-card"><ErrorProjection error={error} locale={locale} /><IconButton purpose="assist" label={zh ? "关闭错误提示" : "Dismiss error"} onClick={() => {
      onDismissFocus();
      setDismissed(true);
      try { dismissTurnError(projectId, sessionId, turnId); }
      catch { setFailure("write"); }
    }}><CloseIcon size={16} aria-hidden="true" /></IconButton></div>}
    {failure && <div role="alert">{failure === "read" ? (zh ? "无法读取错误提示关闭记忆。" : "Could not read dismissed error preferences.") : (zh ? "错误提示关闭记忆未保存，本次界面仍保持关闭。" : "Dismissal was not saved; it remains hidden in this view.")}</div>}
  </div>;
}
