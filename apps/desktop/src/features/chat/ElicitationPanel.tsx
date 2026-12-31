import { useEffect, useRef, useState } from "react";
import { InteractionPanel } from "./InteractionPanel";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { reportedOperation, reportError } from "../../lib/errorReporting";
import type { Locale } from "../../i18n/locales";
import { agentInteractions } from "../../i18n/agentInteractions";
import type { AgentInteractionRequest, ElicitationResponse, FormField } from "../../types/agentInteraction";

import type { InteractionDraft } from "./useAgentInteractions";

type Payload = Extract<AgentInteractionRequest["payload"], { kind: "form" | "url" }>;
function initialText(field: FormField) {
  if (field.enum || field.type === "boolean" || field.default == null) return "";
  return String(field.default);
}

export function ElicitationPanel({ payload, locale, onRespond, onOpenUrl, draft, onDraftChange, blocker = false, onDismiss }: {
  payload: Payload; locale: Locale; onOpenUrl: () => Promise<void>; onRespond: (response: ElicitationResponse) => Promise<void>;
  draft?: InteractionDraft; onDraftChange?: (patch: Partial<InteractionDraft>) => void; blocker?: boolean; onDismiss?: (() => void) | undefined;
}) {
  const t = agentInteractions[locale];
  const form = useRef<HTMLFormElement>(null);
  const submitting = useRef(false);
  const mounted = useRef(true);
  const [busy, setBusy] = useState(false);
  const [localValues, setLocalValues] = useState<Record<string, string | string[]>>({});
  const values = draft?.values ?? localValues;
  const read = (id: string, field: FormField) => Object.hasOwn(values, id) ? values[id] : initialText(field);
  const write = (id: string, value: string | string[]) => { const next = {...values, [id]: value}; onDraftChange ? onDraftChange({values: next}) : setLocalValues(next); };
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  async function respond(action: ElicitationResponse["action"]) {
    if (submitting.current) return;
    if (action === "accept" && !form.current?.reportValidity()) {
      const field = form.current?.querySelector<HTMLInputElement>("input:invalid,select:invalid,textarea:invalid");
      if (field) reportError(field.validationMessage, { locale, title });
      return;
    }
    submitting.current = true; setBusy(true);
    let content: ElicitationResponse["content"] = null;
    if (action === "accept" && payload.kind === "form") {
      const entries: [string, string | string[] | number | boolean][] = [];
      for (const [id, field] of Object.entries(payload.arguments.requestedSchema.properties)) {
        const raw = read(id, field);
        if (!raw?.length) continue;
        entries.push([id, field.type === "boolean" ? raw === "true" : field.type === "number" || field.type === "integer" ? Number(raw) : raw]);
      }
      content = Object.fromEntries(entries);
    }
    try { await reportedOperation(() => onRespond({ action, content }), { locale, title }); }
    catch {  }
    finally { submitting.current = false; if (mounted.current) setBusy(false); }
  }
  const dismiss = () => onDismiss ? onDismiss() : void respond("cancel");
  const title = payload.kind === "form" ? t.form : t.url;
  const submitAction = <ActionButton purpose="advance" type="submit" disabled={busy}>{payload.kind === "form" ? t.submit : t.complete}</ActionButton>;
  return <InteractionPanel title={title} busy={busy} autoFocus={!blocker} onCancel={dismiss}>
    <p>{payload.arguments.message}</p>
    <form ref={form} noValidate onSubmit={event => { event.preventDefault(); void respond("accept"); }}>
      {payload.kind === "form" ? <fieldset disabled={busy} className="elicitation-fields">
        {Object.entries(payload.arguments.requestedSchema.properties).map(([id, field]) => {
          const required = payload.arguments.requestedSchema.required.includes(id);
          const raw = read(id, field);
          const selected = Array.isArray(raw) ? raw : [];
          const input = { value: typeof raw === "string" ? raw : "", required, onChange: (event: React.ChangeEvent<HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement>) => write(id, event.target.value) };
          const label = (value: string, text = value) => {
            const suggested = Array.isArray(field.default) ? field.default.includes(value) : field.default != null && String(field.default) === value;
            return suggested ? (locale === "zh-CN" ? text + "（推荐）" : text + " (recommended)") : text;
          };
          const min = Math.max(1, field.minItems ?? 1);
          const max = Math.min(field.enum?.length ?? 0, field.maxItems ?? Infinity);
          return <label key={id}><span>{field.title}{required ? " *" : ""}</span>
            {field.description && <small>{field.description}</small>}
            {field.type === "array" ? <>
              <small>{locale === "zh-CN" ? `按住 ⌘ 可多选，选择 ${min}–${max} 项` : `Hold ⌘ to select ${min}–${max} options`}</small>
              <select multiple required={required} value={selected}
                ref={element => {
                  const invalid = selected.length > 0 && (selected.length < min || selected.length > max);
                  element?.setCustomValidity(invalid ? (locale === "zh-CN" ? `请选择 ${min}–${max} 项。` : `Select ${min}–${max} options.`) : "");
                }}
                onChange={event => write(id, Array.from(event.currentTarget.selectedOptions, option => option.value))}>
                {field.enum?.map(choice => <option key={choice} value={choice}>{label(choice)}</option>)}
              </select>
            </> : field.enum || field.type === "boolean" ? <select {...input}>
              <option value="">{t.choose}</option>
              {field.type === "boolean" ? <><option value="true">{label("true", t.yes)}</option><option value="false">{label("false", t.no)}</option></> : field.enum?.map(choice => <option key={choice} value={choice}>{label(choice)}</option>)}
            </select> : field.type === "string" && typeof field.default === "string" && /[\r\n]/.test(field.default) ?
              <textarea {...input} minLength={field.minLength ?? undefined} maxLength={field.maxLength ?? 4000} /> :
              <input {...input} type={field.type === "string" ? "text" : "number"} ref={element => { if (!element) return; const length = input.value.length; const invalid = field.type === "string" && length > 0 && ((field.minLength != null && length < field.minLength) || (field.maxLength != null && length > field.maxLength)); element.setCustomValidity(invalid ? (locale === "zh-CN" ? `请按长度要求填写：${field.minLength ?? 0}–${field.maxLength ?? 4000} 个字符。` : `Use ${field.minLength ?? 0}–${field.maxLength ?? 4000} characters.`) : ""); }} minLength={field.minLength ?? undefined} maxLength={field.maxLength ?? 4000} min={field.minimum ?? undefined} max={field.maximum ?? undefined} step={field.type === "integer" ? 1 : "any"} />}
          </label>;
        })}
      </fieldset> : payload.kind === "url" ? <div className="elicitation-url"><a href={payload.arguments.url} onClick={event => { event.preventDefault(); if (!busy) void reportedOperation(onOpenUrl, { locale, title }).catch(() => undefined); }}>{payload.arguments.url}</a><p>{t.external}</p></div> : null}
      <ActionGroup as="footer" secondary={<>
        <ActionButton purpose="assist" type="button" disabled={busy} onClick={dismiss}>{t.cancel}</ActionButton>
        <ActionButton purpose="assist" type="button" disabled={busy} onClick={() => void respond("decline")}>{t.decline}</ActionButton>
      </>} primary={submitAction} />
    </form>
  </InteractionPanel>;
}
