import { DraftOpenSpecCheck, draftOpenSpecHeading } from "./DraftOpenSpecCheck";
import { draftOpenSpecCheck } from "./startupChecks";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { ApplicationCommandError } from "../../lib/errors";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import type { CheckItem } from "../../types/checks";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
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
  const needsRevision = openSpec?.state.status === "settled" && openSpec.state.conclusion.kind === "blocked";
  const title = actionTitle ?? (openSpec ? draftOpenSpecHeading(openSpec, t) : failure ? t.errorTitle : t.executionUnreadyTitle);
  return <Dialog>
    <section className="confirmation-card" role="dialog" aria-modal="true" aria-labelledby="execution-unready-title">
      <header>
        <h2 id="execution-unready-title" className="settings-section-title">{title}</h2>
        <DialogCloseButton label={t.close} onClick={onClose} />
      </header>
      <DialogBody>
        {changeTitle && <p className="eyebrow">{changeTitle}</p>}
        {openSpec ? <>
          <p className="settings-section-description">{needsRevision ? t.draftOpenSpecRevisionHelp : t.draftOpenSpecFailureHelp}</p>
          <DraftOpenSpecCheck check={openSpec} t={t} />
        </> : <>
          {failure ? <ErrorProjection error={failure} fallback={t.unknownError} /> : <p className="settings-section-description">{t.executionUnreadyDescription}</p>}
          <EnvironmentCheckList checks={checks} t={t} />
        </>}
      </DialogBody>
      {openSpec ? needsRevision && onOpenDefinition && <ActionGroup className="confirmation-actions"
        primary={<ActionButton purpose="entry" onClick={onOpenDefinition}>{t.draftOpenSpecOpenDefinition}</ActionButton>} />
        : <ActionGroup className="confirmation-actions"
          secondary={<ActionButton purpose="assist" onClick={onClose}>{t.cancel}</ActionButton>}
          primary={<ActionButton purpose="entry" onClick={onOpenSettings}>{t.executionUnreadyOpenSettings}</ActionButton>} />}
    </section>
  </Dialog>;
}
