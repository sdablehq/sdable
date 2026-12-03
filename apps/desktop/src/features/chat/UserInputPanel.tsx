import { useEffect, useId, useRef, useState } from "react";
import { InteractionPanel } from "./InteractionPanel";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { reportedOperation } from "../../lib/errorReporting";
import { CloseIcon, EditIcon } from "../../components/ui/icons";
import { IconButton } from "../../components/ui/IconButton";
import { locales, type Locale } from "../../i18n/locales";
import type { InteractionDraft } from "./useAgentInteractions";
import type { UserInputRequest, UserInputResponse } from "../../types/userInput";

export function UserInputPanel({ request, locale, onRespond, draft, onDraftChange, blocker = false, canContinue = false, onDismiss }: {
  request: UserInputRequest; locale: Locale; onRespond: (response: UserInputResponse, continueSession?: boolean) => Promise<void>;
  draft?: InteractionDraft; onDraftChange?: (patch: Partial<InteractionDraft>) => void; blocker?: boolean; canContinue?: boolean; onDismiss?: (() => void) | undefined;
}) {
  const t = locales[locale];
  const [localChoices, setLocalChoices] = useState<Record<string, number>>({});
  const [localCustom, setLocalCustom] = useState<Record<string, string>>({});
  const choices = draft?.choices ?? localChoices, custom = draft?.custom ?? localCustom;
  const group = useId();
  const choose = (id: string, value: number) => { const next = {...choices, [id]: value}; onDraftChange ? onDraftChange({choices: next}) : setLocalChoices(next); };
  const write = (id: string, value: string) => { const next = {...custom, [id]: value}; onDraftChange ? onDraftChange({custom: next}) : setLocalCustom(next); };
  const [busy, setBusy] = useState(false);
  const submitting = useRef(false);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const answers = Object.fromEntries(request.questions.map(question => {
    const choice = choices[question.id];
    return [question.id, { answers: [choice === undefined ? "" : choice === -1 ? (custom[question.id] ?? "").trim() : question.options[choice]?.label ?? ""] }];
  }));
  async function respond(cancelled: boolean, continueSession = false) {
    if (submitting.current) return;
    submitting.current = true; setBusy(true);
    try { await reportedOperation(() => onRespond({cancelled, answers: cancelled ? {} : answers}, continueSession), { locale, title: t.discussionInputTitle }); }
    catch {  }
    finally { submitting.current = false; if (mounted.current) setBusy(false); }
  }
  const dismiss = () => onDismiss ? onDismiss() : void respond(true);
  const processAction = <ActionButton purpose="advance" disabled={busy || Object.values(answers).some(answer => !answer.answers[0])} onClick={() => void respond(false)}>{blocker ? (locale === "zh-CN" ? "处理" : "Process") : t.discussionSubmitAnswer}</ActionButton>;
  const continueAction = <ActionButton purpose="advance" disabled={busy || !canContinue || Object.values(answers).some(answer => !answer.answers[0])} onClick={() => void respond(false, true)}>{locale === "zh-CN" ? "处理并继续" : "Process and continue"}</ActionButton>;
  return <InteractionPanel title={t.discussionInputTitle} showTitle={false} focusPanel autoFocus={!blocker} className="agent-interaction-panel--questions" busy={busy} onCancel={dismiss}>
    <header className="user-input-panel__heading"><h2>{t.discussionInputTitle}</h2><IconButton purpose="assist" className="user-input-panel__close" label={t.cancel} disabled={busy} onClick={dismiss}><CloseIcon size={18} aria-hidden="true" /></IconButton></header>
    {request.questions.map(question => <fieldset key={question.id} disabled={busy} className="user-input-question">
      <legend>{question.question}</legend>
      {question.options.map((option, index) => <label key={option.label} data-selected={choices[question.id] === index}>
        <input type="radio" name={`${group}:${question.id}`} checked={choices[question.id] === index} onChange={() => choose(question.id, index)} />
        <span className="user-input-option__number" aria-hidden="true">{index + 1}</span>
        <span><strong>{option.label}</strong>{option.description && <small>{option.description}</small>}</span>
      </label>)}
      <label className="user-input-custom" data-selected={choices[question.id] === -1}>
        <span className="user-input-custom__icon"><EditIcon size={16} aria-hidden="true" /></span>
        <textarea aria-label={`${question.header}: ${t.discussionCustomAnswer}`} placeholder={t.discussionCustomAnswer} value={custom[question.id] ?? ""} maxLength={4000} onFocus={() => choose(question.id, -1)} onChange={event => write(question.id, event.target.value)} />
      </label>
    </fieldset>)}
    <ActionGroup as="footer" secondary={<>
      <ActionButton purpose="assist" disabled={busy} onClick={dismiss}>{t.discussionSkipAnswer}</ActionButton>
      {blocker && processAction}
    </>} primary={blocker ? continueAction : processAction} />
  </InteractionPanel>;
}
