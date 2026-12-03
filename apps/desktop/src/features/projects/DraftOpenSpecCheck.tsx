import { CheckList } from "../../components/ui/CheckList";
import type { Translation } from "../../i18n/locales";
import type { CheckItem } from "../../types/checks";

export function draftOpenSpecHeading(check: CheckItem, t: Translation) {
  if (check.state.status !== "settled") return t.draftOpenSpecTitle;
  const conclusion = check.state.conclusion;
  if (conclusion.kind === "blocked") return conclusion.reason.code === "noApplicableDefinition" ? t.draftOpenSpecNotApplicable : t.draftOpenSpecNeedsRevision;
  if (conclusion.kind === "failed") return t.draftOpenSpecFailed;
  return t.draftOpenSpecTitle;
}

export function DraftOpenSpecCheck({ check, t, historical = false }: { check: CheckItem; t: Translation; historical?: boolean }) {
  return <CheckList checks={[check]} label={historical ? t.draftOpenSpecPrevious : t.draftOpenSpecTitle}
    title={() => t.draftOpenSpecTitle} reason={value => value.code === "definitionNeedsRevision" ? t.draftOpenSpecNeedsRevision
      : value.code === "noApplicableDefinition" ? t.draftOpenSpecNotApplicable : t.acceptCheckReasonUnavailable}
    observationLabel={historical ? t.draftOpenSpecPrevious : undefined} t={t} expandable />;
}
