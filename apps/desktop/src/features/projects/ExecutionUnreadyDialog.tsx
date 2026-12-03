import { DraftOpenSpecCheck, draftOpenSpecHeading } from "./DraftOpenSpecCheck";
import { draftOpenSpecCheck } from "./startupChecks";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { ApplicationCommandError } from "../../lib/errors";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import type { CheckItem } from "../../types/checks";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import type { Translation } from "../../i18n/locales";
import type { ExecutionUnreadyComponent } from "../../types/runtime";

type Props = {
  components: ExecutionUnreadyComponent[];
  checks: CheckItem[];
  failure?: ApplicationCommandError | undefined;
  t: Translation;
  actionTitle?: string;
  changeTitle?: string;
  onClose: () => void;
  onOpenSettings: () => void;
  onOpenDefinition?: () => void;
};

export function ExecutionUnreadyDialog({ checks, failure, t, actionTitle, changeTitle, onClose, onOpenSettings, onOpenDefinition }: Props) {
  if (checks.length === 0) return null;
  const openSpec = draftOpenSpecCheck(checks);
  if (openSpec) {
    const needsRevision = openSpec.state.status === "settled" && openSpec.state.conclusion.kind === "blocked";
    return <Dialog><section className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="execution-unready-title">
      <DialogCloseButton label={t.close} onClick={onClose}/>
      <h2 id="execution-unready-title" className="settings-section-title">{actionTitle ?? draftOpenSpecHeading(openSpec, t)}</h2>
      {changeTitle && <p className="eyebrow">{changeTitle}</p>}
      <p className="settings-section-description">{needsRevision ? t.draftOpenSpecRevisionHelp : t.draftOpenSpecFailureHelp}</p>
      <DraftOpenSpecCheck check={openSpec} t={t} />
      <ActionGroup className="confirmation-actions"
        secondary={needsRevision && onOpenDefinition ? <ActionButton purpose="assist" onClick={onClose}>{t.close}</ActionButton> : undefined}
        primary={<ActionButton purpose="entry" onClick={needsRevision && onOpenDefinition ? onOpenDefinition : onClose}>
          {needsRevision && onOpenDefinition ? t.draftOpenSpecOpenDefinition : t.close}
        </ActionButton>} />
    </section></Dialog>;
  }
  return <Dialog><section className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="execution-unready-title">
    <DialogCloseButton label={t.close} onClick={onClose}/>
    <h2 id="execution-unready-title" className="settings-section-title">{actionTitle ?? (failure ? t.errorTitle : t.executionUnreadyTitle)}</h2>
    {changeTitle && <p className="eyebrow">{changeTitle}</p>}
    {failure ? <ErrorProjection error={failure} fallback={t.unknownError} /> : <p className="settings-section-description">{t.executionUnreadyDescription}</p>}
    <EnvironmentCheckList checks={checks} t={t} />
    <ActionGroup className="confirmation-actions"
      secondary={<ActionButton purpose="assist" onClick={onClose}>{t.cancel}</ActionButton>}
      primary={<ActionButton purpose="entry" onClick={onOpenSettings}>{t.executionUnreadyOpenSettings}</ActionButton>} />
  </section></Dialog>;
}
