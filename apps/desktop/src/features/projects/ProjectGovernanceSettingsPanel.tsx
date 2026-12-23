import { ProjectSchemaOptions, selectedProjectSchema, projectSchemaChoice } from "./ProjectSchemaOptions";
import { useEffect, useState } from "react";
import type { Translation } from "../../i18n/locales";
import { configureProjectOpenSpecSchema, readProjectOpenSpecGovernance } from "../../lib/desktop";
import type { ProjectGovernanceSelection } from "../../types/semantics";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { SettingsGroup } from "../settings/SettingsGroup";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";

export function ProjectGovernanceSettingsPanel({
  projectId,
  t,
}: {
  projectId: string;
  t: Translation;
}) {
  const [selection, setSelection] = useState<ProjectGovernanceSelection | null>(null);
  const [mode, setMode] = useState("sdable");
  const [externalSchema, setExternalSchema] = useState("");
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<unknown>(null);

  async function read() {
    setLoading(true);
    setError(null);
    try {
      const current = await readProjectOpenSpecGovernance(projectId);
      setSelection(current);
      setMode(projectSchemaChoice(current));
      if (current.mode === "external") setExternalSchema(current.schema);
    } catch (reason) {
      setError(reason);
    } finally {
      setLoading(false);
    }
  }

  useEffect(() => { void read(); }, [projectId]);

  const schema = selectedProjectSchema(mode, externalSchema);
  const switching = Boolean(selection && schema && schema !== selection.schema);
  const savedMode = selection ? projectSchemaChoice(selection) : "";
  const savedExternal = selection?.mode === "external" ? selection.schema : "";
  const draftDirty = Boolean(selection) && (mode !== savedMode || (mode === "external" && externalSchema !== savedExternal));
  useUnsavedDraft(projectId, "project-governance-draft", draftDirty);
  async function save() {
    if (!schema || saving) return;
    setSaving(true);
    setError(null);
    try {
      const next = await configureProjectOpenSpecSchema(projectId, schema);
      setSelection(next);
      setMode(projectSchemaChoice(next));
      if (next.mode === "external") setExternalSchema(next.schema);
    } catch (reason) {
      setError(reason);
    } finally {
      setSaving(false);
    }
  }

  return <SettingsGroup title={t.projectSchemaTitle}>
    <div className="settings-preference-row project-governance-setting">
      <div className="project-governance-setting__fields">
        <label>
          <span>{t.projectSchemaCurrent}</span>
          <strong>{loading ? t.loading : selection?.schema ?? t.projectSchemaNone}</strong>
        </label>
        <label>
          <span>{t.projectSchemaNext}</span>
          <select value={mode} onChange={event => setMode(event.target.value)} disabled={loading || saving}>
            {!mode && <option value="" disabled>{t.projectIntakeSchemaSelect}</option>}
            <ProjectSchemaOptions t={t} />
          </select>
        </label>
        {mode === "external" && <input value={externalSchema} onChange={event => setExternalSchema(event.target.value)} placeholder={t.projectIntakeExternalSchemaPlaceholder} aria-label={t.projectIntakeExternalSchemaPlaceholder} disabled={loading || saving} />}
        {switching && selection && <p className="project-governance-setting__warning" role="status">
          {t.projectSchemaSwitchWarning.replace("{current}", selection.schema).replace("{next}", schema)}
        </p>}
      </div>
      <ActionButton purpose="assist" busy={saving} busyLabel={t.projectSchemaSaving} onClick={() => void save()}
        disabled={loading || saving || !selection || !schema || (mode === "external" && !externalSchema.trim())}>
        {t.updateProjectSchema}
      </ActionButton>
    </div>
    {selection?.warnings?.map(warning => (
      <p role="status" key={warning.path + warning.message}>{warning.path} · {warning.message}</p>
    ))}
    <ErrorProjection error={error} fallback={t.unknownError} title={t.errorTitle} />
  </SettingsGroup>;
}
