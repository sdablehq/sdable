import { useId, type ReactNode } from "react";
import { ActionButton } from "./ActionButton";
import { Dialog, DialogCloseButton } from "./Dialog";
import { ProgressDrawer } from "./ProgressDrawer";
import { useDisplayClock } from "./useDisplayClock";

type Props = {
  title: string;
  context?: string | undefined;
  startedAtMs?: number;
  finishedAtMs?: number | undefined;
  busy?: boolean;
  closeLabel: string;
  dismissible?: boolean;
  focusTitleOnOpen?: boolean;
  onClose: () => void;
  actions?: ReactNode;
  status?: string | undefined;
  details?: ReactNode;
  detailsLabel?: string | undefined;
  children: ReactNode;
};

function setInitialFocusTarget(heading: HTMLHeadingElement | null) {
  if (!heading) return;
  heading.setAttribute("autofocus", "");
  return () => heading.removeAttribute("autofocus");
}

export function ProgressDialog({ title, context, startedAtMs, finishedAtMs, busy, closeLabel, dismissible = true, focusTitleOnOpen = false, onClose, actions, status, details, detailsLabel, children }: Props) {
  const titleId = useId();
  const clockMs = useDisplayClock(finishedAtMs === undefined && startedAtMs !== undefined) ?? Date.now();
  const terminal = finishedAtMs !== undefined;
  const elapsedSeconds = Math.max(0, Math.floor(((finishedAtMs ?? clockMs) - (startedAtMs ?? clockMs)) / 1000));
  const active = busy ?? !terminal;
  return <Dialog className="action-execution-dialog" forceModal dismissOnBackdrop={false}
    labelledBy={titleId} busy={active} {...(dismissible ? { onClose } : {})}>
    <div className="confirmation-card">
      {dismissible && <DialogCloseButton label={closeLabel} onClick={onClose} />}
      <header className={`progress-dialog__header${dismissible ? " progress-dialog__header--dismissible" : ""}`}>
        <h2 id={titleId} tabIndex={focusTitleOnOpen ? -1 : undefined}
          ref={focusTitleOnOpen ? setInitialFocusTarget : undefined}>{title}</h2>
        {context && <span className="progress-dialog__context eyebrow" title={context}>{context}</span>}
        {startedAtMs !== undefined && <time className="progress-dialog__elapsed eyebrow" dateTime={`PT${elapsedSeconds}S`}>{elapsedSeconds}s</time>}
      </header>
      <div className="action-execution-dialog__progress">{children}</div>
      {details != null && detailsLabel && <ProgressDrawer label={detailsLabel}>{details}</ProgressDrawer>}
      {(status || actions) && <div className="confirmation-actions progress-dialog__operations">
        {actions}
        {status && (active
          ? <span role="status"><ActionButton type="button" purpose="advance" busy>{status}</ActionButton></span>
          : <span className="progress-dialog__status" role="status">{status}</span>)}
      </div>}
    </div>
  </Dialog>;
}
