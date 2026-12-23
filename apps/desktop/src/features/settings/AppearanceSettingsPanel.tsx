import { ActionButton } from "../../components/ui/ActionButton";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import { ErrorCopyButton } from "../../components/ui/ErrorCopyButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { useEffect, useId, useState, type ReactNode } from "react";
import { reportError } from "../../lib/errorReporting";
import { copyText } from "../../lib/clipboard";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale } from "../../i18n/locales";
import { DEFAULT_THEME_COLORS, defaultTheme, importTheme, validSize, type ColorMode, type AppearanceValues, type ThemeAppearance } from "../../preferences/appearance";
import type { AppearanceSettings, ThemePreference } from "../../preferences/theme";
import { appearanceCopy, type AppearanceCopy } from "./appearanceCopy";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import "./AppearanceSettingsPanel.scss";
import "../../styles/appearance.scss";

function Row({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return <SettingsRow label={label} description={hint}>{children}</SettingsRow>;
}

function reasonCopy(reason: string, copy: AppearanceCopy): string {
  switch (reason) {
    case "foreground-contrast": return copy.foregroundContrastError;
    case "surface-contrast": return copy.surfaceContrastError;
    case "focus-contrast": return copy.focusContrastError;
    default: return copy.importError;
  }
}

function ValueInput({ label, value, onCommit, numeric = false, copy, projectId }: { label: string; value: string; onCommit: (value: string) => boolean; numeric?: boolean; copy: AppearanceCopy; projectId?: string | undefined }) {
  const [draft, setDraft] = useState(value);
  const [invalid, setInvalid] = useState(false);
  useUnsavedDraft(projectId, "appearance-size-draft", draft !== value || invalid);
  const id = useId();
  function commit() { setInvalid(!onCommit(draft)); }
  return <div className="appearance-value"><input aria-label={label} aria-invalid={invalid} aria-describedby={invalid ? id : undefined} type={numeric ? "number" : "text"} min={numeric ? 10 : undefined} max={numeric ? 24 : undefined} step={numeric ? 1 : undefined} value={draft} onChange={(event) => setDraft(event.target.value)} onBlur={commit} onKeyDown={(event) => { if (event.key === "Enter") commit(); if (event.key === "Escape") { setDraft(value); setInvalid(false); } }} />{numeric && <span>{copy.px}</span>}{invalid && <span id={id} role="alert" className="appearance-validation">{copy.invalid}<ErrorCopyButton error={label + ": " + copy.invalid + "\n" + draft} /></span>}</div>;
}

function ColorField({ mode, field, theme, update, copy, projectId }: { mode: ColorMode; field: "accent" | "background" | "foreground"; theme: ThemeAppearance; update: (patch: Partial<ThemeAppearance>) => string | null; copy: AppearanceCopy; projectId?: string | undefined }) {
  const effective = theme[field] ?? DEFAULT_THEME_COLORS[mode][field];
  const [draft, setDraft] = useState(effective);
  const [error, setError] = useState("");
  useUnsavedDraft(projectId, "appearance-color-draft", draft !== effective || Boolean(error));
  const id = useId();
  const label = `${mode === "light" ? copy.lightTheme : copy.darkTheme} ${copy[field]}`;
  useEffect(() => { setDraft(effective); setError(""); }, [theme[field], effective]);
  function commit(next: string | null, submitted = false) {
    if (next !== null && !/^#[0-9a-f]{6}$/i.test(next)) { setError(copy.invalidColor); if (submitted) reportError(copy.invalidColor, { title: label }); return; }
    const reason = update({ [field]: next });
    setError(reason === null ? "" : reasonCopy(reason, copy));
    if (reason !== null && submitted) reportError(reasonCopy(reason, copy), { title: label });
  }
  return <Row label={copy[field]}>
    <input type="color" aria-label={`${label} ${copy.colors}`} value={/^#[0-9a-f]{6}$/i.test(draft) ? draft : effective} onChange={(event) => { setDraft(event.target.value); commit(event.target.value); }} />
    <div className="appearance-value"><input type="text" aria-label={label} aria-invalid={Boolean(error)} aria-describedby={error ? id : undefined} value={draft} onChange={(event) => setDraft(event.target.value)} onBlur={() => commit(draft)} onKeyDown={(event) => { if (event.key === "Enter") commit(draft, true); if (event.key === "Escape") { setDraft(effective); setError(""); } }} />{error && <span id={id} role="alert" className="appearance-validation">{error}<ErrorCopyButton error={`${label}: ${error}\n${draft}`} /></span>}</div>
    <ActionButton purpose="assist" type="button" disabled={theme[field] === null} aria-label={`${label} ${copy.defaultColor}`} onClick={() => { setDraft(DEFAULT_THEME_COLORS[mode][field]); commit(null); }}>{copy.defaultColor}</ActionButton>
  </Row>;
}

function ThemeEditor({ mode, value, savedInvalid, update, copy, locale, projectId }: { mode: ColorMode; value: ThemeAppearance; savedInvalid: string | null; update: (patch: Partial<ThemeAppearance>, replace?: boolean) => string | null; copy: AppearanceCopy; locale: Locale; projectId?: string | undefined }) {
  const [importing, setImporting] = useState(false);
  const [source, setSource] = useState("");
  useUnsavedDraft(projectId, "appearance-import-draft", importing && Boolean(source));
  const [message, setMessage] = useState("");
  const [contrastDraft, setContrastDraft] = useState(value.contrast);
  const label = mode === "light" ? copy.lightTheme : copy.darkTheme;
  useEffect(() => { setContrastDraft(value.contrast); }, [value.contrast]);
  async function copyTheme() {
    setMessage("");
    try { await copyText(JSON.stringify(value, null, 2), { locale, title: copy.clipboardError }); setMessage(copy.copied); }
    catch {  }
  }
  function commitTheme(next: Partial<ThemeAppearance>, replace = false) {
    const reason = update(next, replace);
    setMessage(reason === null ? "" : reasonCopy(reason, copy));
    if (reason !== null) reportError(reasonCopy(reason, copy), { locale, title: label });
    return reason === null;
  }
  return <SettingsGroup title={label}>
    <footer><ActionButton purpose="manage" type="button" onClick={() => { setImporting(!importing); setMessage(""); }}>{copy.import}</ActionButton><ActionButton purpose="assist" type="button" onClick={() => void copyTheme()}>{copy.copy}</ActionButton><ActionButton purpose="manage" type="button" onClick={() => commitTheme(defaultTheme(), true)}>{copy.resetTheme}</ActionButton></footer>
    {savedInvalid && <div className="appearance-theme-invalid" role="alert"><p>{copy.savedThemeInvalid} {reasonCopy(savedInvalid, copy)}</p><label>{copy.savedThemeRaw}<textarea aria-label={`${label} ${copy.savedThemeRaw}`} value={JSON.stringify(value, null, 2)} readOnly rows={6} /></label></div>}
    {message && (message === copy.copied ? <p role="status">{message}</p> : <ErrorProjection error={message} locale={locale} compact />)}
    {importing && <div className="appearance-import"><label>{copy.importHint}<textarea aria-label={`${label} JSON`} value={source} onChange={(event) => setSource(event.target.value)} /></label><ActionGroup primary={<ActionButton purpose="advance" type="button" onClick={() => { try { if (commitTheme(importTheme(source), true)) setImporting(false); } catch (error) { setMessage(copy.importError); reportError(error, { locale, title: copy.importError }); } }}>{copy.apply}</ActionButton>} secondary={<ActionButton purpose="assist" type="button" onClick={() => setImporting(false)}>{copy.cancel}</ActionButton>} /></div>}
    {(["accent", "background", "foreground"] as const).map((field) => <ColorField key={`${mode}-${field}`} mode={mode} field={field} theme={value} update={update} copy={copy} projectId={projectId} />)}
    <Row label={copy.contrast} hint={copy.contrastHint}><input type="range" aria-label={`${label} ${copy.contrast}`} min={0} max={100} step={1} value={contrastDraft} onChange={(event) => { const next = Number(event.target.value); setContrastDraft(next); commitTheme({ contrast: next }); }} /><output>{contrastDraft}</output></Row>
  </SettingsGroup>;
}

function FontEditor({ value, update, copy, children }: { children: ReactNode; value: AppearanceValues; update: (patch: Partial<AppearanceValues>) => void; copy: AppearanceCopy }) {
  return <>
    {(["ui", "content", "code"] as const).map((target) => {
      const font = `${target}Font` as const;
      const weight = `${target}Weight` as const;
      return <Row key={target} label={copy[font]} hint={copy[`${target}Target`]}>
        <select aria-label={copy[font]} value={value[font]} onChange={(event) => update({ [font]: event.target.value })}>
          {target === "content" && <option value="inherit">{copy.inherit}</option>}
          <option value="system">{copy.systemFont}</option>
          {target === "code" ? <><option value="menlo">{copy.menlo}</option><option value="consolas">{copy.consolas}</option></> : <><option value="sans">{copy.sans}</option><option value="serif">{copy.serif}</option><option value="mono">{copy.mono}</option></>}
        </select>
        <select aria-label={`${copy[font]} ${copy.weight}`} value={value[weight]} onChange={(event) => update({ [weight]: Number(event.target.value) })}><option value={400}>{copy.regular}</option><option value={500}>{copy.medium}</option><option value={600}>{copy.semibold}</option></select>
      </Row>;
    })}
    {children}
  </>;
}

export function AppearanceSettingsPanel({ theme, setTheme, settings, locale, projectId }: { theme: ThemePreference; setTheme: (theme: ThemePreference) => void; settings: AppearanceSettings; locale: Locale; projectId?: string | undefined }) {
  const c = appearanceCopy(locale);
  const { appearance: value, setAppearance: update, setThemeAppearance, resetAppearance, storageError, retryStorage, invalidThemes, sidebarUnavailable } = settings;
  return <div className="settings-pane appearance-settings">
    {storageError && <SettingsGroup title={storageError === "read" ? c.storageReadError : c.storageError}><div><ErrorProjection error={storageError === "read" ? c.storageReadError : c.storageError} locale={locale} /><ActionButton purpose="assist" type="button" onClick={retryStorage}>{storageError === "read" ? c.retryRead : c.retry}</ActionButton></div></SettingsGroup>}
    <section className="appearance-theme-section" aria-label={c.theme}><h2 className="settings-section-title">{c.theme}</h2>
    <section aria-label={c.theme} className="appearance-modes">{(["system", "light", "dark"] as const).map((mode) => <button type="button" aria-pressed={theme === mode} className="appearance-mode" key={mode} onClick={() => setTheme(mode)}><span className={`appearance-mode__sample appearance-mode__sample--${mode}`} aria-hidden="true"><span /><span /><span /></span><span>{c[mode]}</span></button>)}</section>
    </section>
    <SettingsGroup title={c.preview}>
    <section className="appearance-preview" aria-label={c.preview}>
      <div className="assistant-thread"><div className="assistant-thread__viewport"><div className="assistant-message assistant-message--user"><div className="assistant-message__user-bubble">{c.previewMessage}</div></div><div className="assistant-message"><div className="assistant-markdown"><p>{c.previewReply}</p><pre><code>{'const appearance = "Sdable";\nconsole.log(appearance);'}</code></pre></div></div></div><div className="assistant-composer"><textarea aria-label={c.previewInput} placeholder={c.previewInput} rows={1} /></div></div>
    </section>
    </SettingsGroup>
    {(["light", "dark"] as const).map((mode) => <ThemeEditor key={mode} mode={mode} value={value[mode]} savedInvalid={invalidThemes[mode]} copy={c} locale={locale} projectId={projectId} update={(patch, replace) => setThemeAppearance(mode, patch, replace)} />)}
    <SettingsGroup title={c.preferences}>
    <FontEditor value={value} update={update} copy={c}>
    {(["uiSize", "codeSize"] as const).map((field) => <Row key={field} label={c[field]} hint={c[`${field}Hint`]}><ValueInput key={value[field]} label={c[field]} value={String(value[field])} numeric copy={c} projectId={projectId} onCommit={(next) => { if (!next.trim() || !validSize(Number(next))) return false; if (Number(next) !== value[field]) update({ [field]: Number(next) }); return true; }} /></Row>)}
    </FontEditor>
    <Row label={c.translucent} hint={c.translucentHint}><input type="checkbox" role="switch" aria-label={c.translucent} checked={value.translucentSidebar} onChange={(event) => update({ translucentSidebar: event.target.checked })} />{sidebarUnavailable && <p className="appearance-sidebar-note" role="status">{c.translucentUnavailable}</p>}</Row>
      <Row label={c.pointer}><input type="checkbox" role="switch" aria-label={c.pointer} checked={value.pointerCursor} onChange={(event) => update({ pointerCursor: event.target.checked })} /></Row>
      <Row label={c.motion}><select aria-label={c.motion} value={value.reducedMotion} onChange={(event) => update({ reducedMotion: event.target.value as typeof value.reducedMotion })}>{(["system", "on", "off"] as const).map((option) => <option key={option} value={option}>{c[option]}</option>)}</select></Row>
      <Row label={c.smoothing} hint={c.smoothingHint}><input type="checkbox" role="switch" aria-label={c.smoothing} checked={value.fontSmoothing} onChange={(event) => update({ fontSmoothing: event.target.checked })} /></Row>
    </SettingsGroup>
    <SettingsGroup title={c.resetGroup}><footer><ActionButton purpose="manage" type="button" onClick={resetAppearance}>{c.reset}</ActionButton></footer></SettingsGroup>
  </div>;
}
