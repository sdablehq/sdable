import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { DefinitionSaveCommand } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import type { DefinitionRecoveryFeedback } from "./useDefinitionRecovery";

export function DefinitionRecoveryContent({ sessionId, command, locale, feedback, onResume }: {
  sessionId: string; command: DefinitionSaveCommand; locale: Locale; feedback: DefinitionRecoveryFeedback | null; onResume: (sessionId: string, commandId: string) => Promise<void>;
}) {
  const zh = locale === "zh-CN";
  const current = feedback?.sessionId === sessionId && feedback.commandId === command.commandId ? feedback : null;
  return <section className="definition-recovery" aria-label={zh ? "恢复已确认方案" : "Resume confirmed Definition"}>
    <p>{zh ? "方案已确认，但保存尚未完成。可继续保存原方案，无需再次确认。" : "The proposal was confirmed, but saving is unfinished. Resume saving the original proposal."}</p>
    {current?.error && <ErrorProjection error={current.error} locale={locale} compact />}
    <ActionGroup as="footer" primary={<ActionButton purpose="advance" disabled={current?.busy ?? false} onClick={() => void onResume(sessionId, command.commandId)}>{zh ? "继续保存已确认方案" : "Resume saving"}</ActionButton>} />
  </section>;
}
