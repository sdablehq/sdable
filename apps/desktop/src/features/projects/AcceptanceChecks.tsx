import { CheckList } from "../../components/ui/CheckList";
import type { CheckItem } from "../../types/checks";
import type { Translation } from "../../i18n/locales";

export function AcceptanceChecks({ checks, t, density = "comfortable", expandable = false }: {
  expandable?: boolean; checks: readonly CheckItem[]; t: Translation; density?: "compact" | "comfortable";
}) {
  return <CheckList checks={checks} label={t.acceptChecks} t={t} density={density} expandable={expandable}
    title={check => { const translated = t.acceptCheckTitle(check.id); return translated === check.id ? t.acceptChecks : translated; }}
    reason={reason => { const blocker = t.acceptPreflightBlocker(reason.code); return t.acceptCheckReason(reason.code) ?? (blocker !== reason.code ? blocker : t.acceptCheckReasonUnavailable); }} />;
}
