import { GlobeIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import type { PrincipleRecord } from "../../types/semantics";

type Props = {
  principles: PrincipleRecord[];
  selectedKeys: string[];
  effectiveKeys?: string[];
  disabled?: boolean;
  t: Translation;
  onChange?: ((keys: string[]) => void) | undefined;
};

export function ChangePrincipleChoices({ principles, selectedKeys, effectiveKeys, disabled, t, onChange }: Props) {
  const editable = Boolean(onChange);
  const lookup = (key: string) => principles.find((item) => item.key === key || item.legacyKey === key);
  const selected = selectedKeys.map((key) => lookup(key)?.key ?? key);
  const options = editable ? principles : (effectiveKeys ?? []).map((key) =>
    lookup(key) ?? { key, title: key, application: "optional" as const });
  if (!options.length) return <small className="muted">{t.emptyPrinciples}</small>;
  return <fieldset className="detail-principle-choices" disabled={disabled} aria-label={t.principles}>
    {options.map((principle) => {
      const base = principle.application === "base";
      const checked = !editable || base || selected.includes(principle.key);
      return <label className={`detail-principle-choice${base ? " detail-principle-choice--base" : ""}`} key={principle.key}>
        <input type="checkbox" checked={checked} disabled={!editable || base} onChange={(event) => onChange?.(event.target.checked
          ? [...selected, principle.key]
          : selected.filter((key) => key !== principle.key))} />
        <span>{principle.title}</span>
        {"scope" in principle && principle.scope.kind === "global" &&
          <span className="principle-origin" title={t.crossProjectPrinciples}><GlobeIcon size={14} aria-hidden="true" /><span className="sr-only">{t.crossProjectPrinciples}</span></span>}
        <small>{base ? t.basePrinciple : t.optionalPrinciple}</small>
      </label>;
    })}
  </fieldset>;
}
