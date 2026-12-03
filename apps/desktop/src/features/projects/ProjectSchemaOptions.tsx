import type { Translation } from "../../i18n/locales";
import type { ProjectGovernanceSelection } from "../../types/semantics";

const sdableSchema = "sdable-schema-v1";

export function projectSchemaChoice(selection: ProjectGovernanceSelection) {
  return selection.mode === "sdable" && selection.schema !== sdableSchema ? "" : selection.mode;
}

export function selectedProjectSchema(choice: string, external: string) {
  switch (choice) {
    case "sdable": return sdableSchema;
    case "pure": return "spec-driven";
    case "external": return external.trim();
    default: return "";
  }
}

export function ProjectSchemaOptions({ t }: { t: Translation }) {
  return <>
    <option value="sdable">{t.projectIntakeSchemaSdable}</option>
    <option value="pure">{t.projectIntakeSchemaPure}</option>
    <option value="external">{t.projectIntakeSchemaExternal}</option>
  </>;
}
