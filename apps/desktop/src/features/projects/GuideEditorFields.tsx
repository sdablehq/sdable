import type { Translation } from "../../i18n/locales";
import type { GuideDraftInput } from "../../types/guide";

export function GuideEditorFields({ draft, onChange, t, busy }: { draft: GuideDraftInput; onChange: (draft: GuideDraftInput) => void; t: Translation; busy: boolean }) {
  return <fieldset className="guide-editor__fields" disabled={busy}>
    <label><span>{t.guideTitle}</span><input autoFocus placeholder={t.guideTitlePlaceholder} value={draft.title} onChange={event => onChange({ ...draft, title: event.target.value })} /></label>
    <label><span>{t.guideBody}</span><textarea aria-label={t.guideBody} rows={12} placeholder={t.guideBodyPlaceholder} value={draft.body} onChange={event => onChange({ ...draft, body: event.target.value })} /></label>
  </fieldset>;
}
