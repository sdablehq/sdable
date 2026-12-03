import { useEffect, useRef, useState } from "react";
import { InteractionPanel } from "./InteractionPanel";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { reportedOperation, reportError } from "../../lib/errorReporting";
import type { Locale } from "../../i18n/locales";
import { agentInteractions } from "../../i18n/agentInteractions";
import type { AgentInteractionRequest, ElicitationResponse } from "../../types/agentInteraction";

import type { InteractionDraft } from "./useAgentInteractions";

type Payload = Extract<AgentInteractionRequest["payload"], { kind: "form" | "url" }>;
export function ElicitationPanel({ payload, locale, onRespond, onOpenUrl, draft, onDraftChange, blocker = false, canContinue = false, onDismiss }: {
  payload: Payload; locale: Locale; onOpenUrl: () => Promise<void>; onRespond: (response: ElicitationResponse, continueSession?: boolean) => Promise<void>;
  draft?: InteractionDraft; onDraftChange?: (patch: Partial<InteractionDraft>) => void; blocker?: boolean; canContinue?: boolean; onDismiss?: (() => void) | undefined;
}) {
  const t = agentInteractions[locale];
  const form = useRef<HTMLFormElement>(null);
  const submitting = useRef(false);
  const mounted = useRef(true);
  const [busy, setBusy] = useState(false);
  const [localValues, setLocalValues] = useState<Record<string, string>>({});
  const values = draft?.values ?? localValues;
  const write = (id: string, value: string) => { const next = {...values, [id]: value}; onDraftChange ? onDraftChange({values: next}) : setLocalValues(next); };
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  async function respond(action: ElicitationResponse["action"], continueSession = false) {
    if (submitting.current) return;
    if (action === "accept" && !form.current?.reportValidity()) {
      const field = form.current?.querySelector<HTMLInputElement>("input:invalid,select:invalid,textarea:invalid");
      if (field) reportError(field.validationMessage, { locale, title });
      return;
    }
    submitting.current = true; setBusy(true);
    let content: ElicitationResponse["content"] = null;
    if (action === "accept" && payload.kind === "form") {
      content = {};
      for (const [id, field] of Object.entries(payload.arguments.requestedSchema.properties)) {
        const raw = values[id];
        if (raw === undefined || raw === "") continue;
        content[id] = field.type === "boolean" ? raw === "true" : field.type === "number" || field.type === "integer" ? Number(raw) : raw;
      }
    }
    try { await reportedOperation(() => onRespond({ action, content }, continueSession), { locale, title }); }
    catch {  }
    finally { submitting.current = false; if (mounted.current) setBusy(false); }
  }
  const dismiss = () => onDismiss ? onDismiss() : void respond("cancel");
  const title = payload.kind === "form" ? t.form : t.url;
  const processAction = <ActionButton purpose="advance" type="submit" disabled={busy}>{blocker ? (locale === "zh-CN" ? "处理" : "Process") : payload.kind === "form" ? t.submit : t.complete}</ActionButton>;
  const continueAction = <ActionButton purpose="advance" type="button" disabled={busy || !canContinue} onClick={() => void respond("accept", true)}>{locale === "zh-CN" ? "处理并继续" : "Process and continue"}</ActionButton>;
  return <InteractionPanel title={title} busy={busy} autoFocus={!blocker} onCancel={dismiss}>
    <p>{payload.arguments.message}</p>
    <form ref={form} noValidate onSubmit={event => { event.preventDefault(); void respond("accept"); }}>
      {payload.kind === "form" ? <fieldset disabled={busy} className="elicitation-fields">
        {Object.entries(payload.arguments.requestedSchema.properties).map(([id, field]) => {
          const required = payload.arguments.requestedSchema.required.includes(id);
          const input = { value: values[id] ?? "", required, onChange: (event: React.ChangeEvent<HTMLInputElement | HTMLSelectElement>) => write(id, event.target.value) };
          return <label key={id}><span>{field.title}{required ? " *" : ""}</span>
            {field.description && <small>{field.description}</small>}
            {field.enum || field.type === "boolean" ? <select {...input}>
              <option value="">{t.choose}</option>
              {field.type === "boolean" ? <><option value="true">{t.yes}</option><option value="false">{t.no}</option></> : field.enum?.map(choice => <option key={choice} value={choice}>{choice}</option>)}
            </select> : <input {...input} type={field.type === "string" ? "text" : "number"} ref={element => { if (!element) return; const length = (values[id] ?? "").length; const invalid = field.type === "string" && length > 0 && ((field.minLength != null && length < field.minLength) || (field.maxLength != null && length > field.maxLength)); element.setCustomValidity(invalid ? (locale === "zh-CN" ? `请按长度要求填写：${field.minLength ?? 0}–${field.maxLength ?? 4000} 个字符。` : `Use ${field.minLength ?? 0}–${field.maxLength ?? 4000} characters.`) : ""); }} minLength={field.minLength ?? undefined} maxLength={field.maxLength ?? 4000} min={field.minimum ?? undefined} max={field.maximum ?? undefined} step={field.type === "integer" ? 1 : "any"} />}
          </label>;
        })}
      </fieldset> : payload.kind === "url" ? <div className="elicitation-url"><a href={payload.arguments.url} onClick={event => { event.preventDefault(); if (!busy) void reportedOperation(onOpenUrl, { locale, title }).catch(() => undefined); }}>{payload.arguments.url}</a><p>{t.external}</p></div> : null}
      <ActionGroup as="footer" secondary={<>
        <ActionButton purpose="assist" type="button" disabled={busy} onClick={dismiss}>{t.cancel}</ActionButton>
        <ActionButton purpose="assist" type="button" disabled={busy} onClick={() => void respond("decline")}>{t.decline}</ActionButton>
        {blocker && processAction}
      </>} primary={blocker ? continueAction : processAction} />
    </form>
  </InteractionPanel>;
}
