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
  const options = editable ? principles : (effectiveKeys ?? []).map((key) =>
    principles.find((principle) => principle.key === key) ?? { key, title: key, application: "optional" as const });
  if (!options.length) return <small className="muted">{t.emptyPrinciples}</small>;
  return <fieldset className="detail-principle-choices" disabled={disabled} aria-label={t.principles}>
    {options.map((principle) => {
      const base = principle.application === "base";
      const checked = !editable || base || selectedKeys.includes(principle.key);
      return <label className={`detail-principle-choice${base ? " detail-principle-choice--base" : ""}`} key={principle.key}>
        <input type="checkbox" checked={checked} disabled={!editable || base} onChange={(event) => onChange?.(event.target.checked
          ? [...selectedKeys, principle.key]
          : selectedKeys.filter((key) => key !== principle.key))} />
        <span>{principle.title}</span><small>{base ? t.basePrinciple : t.optionalPrinciple}</small>
      </label>;
    })}
  </fieldset>;
}
