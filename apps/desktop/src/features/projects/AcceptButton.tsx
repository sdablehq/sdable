import type { MouseEventHandler } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";

export function AcceptButton({ t, label = t.acceptChange, checking = false, executing, disabled = false, onClick }: {
  t: Translation;
  label?: string;
  checking?: boolean;
  executing: boolean;
  disabled?: boolean;
  onClick?: MouseEventHandler<HTMLButtonElement>;
}) {
  return <ActionButton type="button" purpose="advance" disabled={disabled}
    busy={executing} busyLabel={t.acceptExecutingLabel} onClick={onClick}>
    {checking ? t.acceptCheckingLabel : label}
  </ActionButton>;
}
