import { useEffect, useId, useMemo, useRef, useState } from "react";
import { reportError } from "../../lib/errorReporting";
import Ajv, { type ErrorObject } from "ajv";
import { createTranslator, isControl, rankWith, uiTypeIs, type ControlProps, type LayoutProps } from "@jsonforms/core";
import { JsonForms, JsonFormsDispatch, withJsonFormsControlProps, withJsonFormsLayoutProps } from "@jsonforms/react";
import type { Locale, Translation } from "../../i18n/locales";
import type { ServiceConfigurationDescriptor } from "../../types/serviceConfiguration";

function ServiceControl({ data, description, enabled, errors, handleChange, id, label, path, required, schema, uischema, visible }: ControlProps) {
  if (!visible) return null;
  const hint = uischema.options?.controlHint as string | undefined;
  const field = schema as { type?: string | string[]; enum?: unknown[]; minimum?: number; maximum?: number };
  const type = Array.isArray(field.type) ? field.type[0] : field.type;
  const controlId = `service-config-${id}`;
  const common = { id: controlId, disabled: !enabled, "aria-invalid": Boolean(errors), "aria-describedby": errors ? `${controlId}-error` : description ? `${controlId}-description` : undefined } as const;
  let input;
  if (field.enum) {
    const selected = field.enum.findIndex(option => Object.is(option, data));
    input = <select {...common} value={selected < 0 ? "" : String(selected)} onChange={event => handleChange(path, event.target.value === "" ? undefined : field.enum?.[Number(event.target.value)])}>
      <option value="" disabled={required}>—</option>
      {field.enum.map((option, index) => <option key={index} value={String(index)}>{String(option)}</option>)}
    </select>;
  } else if (type === "boolean") {
    input = <input {...common} type="checkbox" checked={data === true} onChange={event => handleChange(path, event.target.checked)} />;
  } else if (type === "integer" || type === "number") {
    input = <input {...common} type="number" min={field.minimum} max={field.maximum} step={type === "integer" ? 1 : "any"} value={data ?? ""} onChange={event => handleChange(path, event.target.value === "" ? undefined : Number(event.target.value))} />;
  } else if (hint === "command" || hint === "environment") {
    input = <textarea {...common} rows={hint === "environment" ? 3 : 2} value={data ?? ""} spellCheck={false} onChange={event => handleChange(path, event.target.value)} />;
  } else {
    input = <input {...common} type="text" value={data ?? ""} spellCheck={hint !== "workspacePath"} onChange={event => handleChange(path, event.target.value)} />;
  }
  return <div className={`service-config__field${hint ? ` service-config__field--${hint}` : ""}${errors ? " service-config__field--invalid" : ""}`}>
    <label className={type === "boolean" && !field.enum ? "service-config__boolean" : "service-config__label"} htmlFor={controlId}>{type === "boolean" && !field.enum && input}<span>{label}{required && <span aria-hidden="true"> *</span>}</span></label>
    {(type !== "boolean" || field.enum) && input}
    {description && <small id={`${controlId}-description`}>{description}</small>}
    {errors && <small id={`${controlId}-error`} className="service-config__field-error" role="alert">{errors}</small>}
  </div>;
}

function ServiceLayout({ uischema, schema, path, visible, renderers, label }: LayoutProps) {
  if (!visible || !("elements" in uischema) || !Array.isArray(uischema.elements)) return null;
  const type = uischema.type;
  const children = uischema.elements.map((element, index) => <JsonFormsDispatch key={element.type === "Control" && "scope" in element ? element.scope : `${element.type}-${index}`} uischema={element} schema={schema} path={path} {...(renderers === undefined ? {} : { renderers })} />);
  if (type === "Group") return <section className="service-config__group"><h3>{label}</h3><div className="service-config__vertical">{children}</div></section>;
  return <div className={type === "HorizontalLayout" ? "service-config__horizontal" : "service-config__vertical"}>{children}</div>;
}

const renderers = [
  { tester: rankWith(1, isControl), renderer: withJsonFormsControlProps(ServiceControl) },
  ...["Group", "VerticalLayout", "HorizontalLayout"].map(type => ({ tester: rankWith(1, uiTypeIs(type)), renderer: withJsonFormsLayoutProps(ServiceLayout) })),
];

function validationMessage(error: ErrorObject, t: Translation): string {
  switch (error.keyword) {
    case "required": return t.serviceValidationRequired;
    case "type": return t.serviceValidationType;
    case "enum": case "const": return t.serviceValidationChoice;
    case "minimum": return t.serviceValidationMinimum(Number(error.params.limit));
    case "maximum": return t.serviceValidationMaximum(Number(error.params.limit));
    case "minLength": return t.serviceValidationMinLength(Number(error.params.limit));
    case "maxLength": return t.serviceValidationMaxLength(Number(error.params.limit));
    case "pattern": return t.serviceValidationPattern;
    default: return t.serviceValidationValue;
  }
}

type Props = {
  descriptor: ServiceConfigurationDescriptor;
  configuration: Record<string, unknown>;
  locale: Locale;
  saveRequest: number;
  saveState: "idle" | "saving" | "saved" | "failed";
  disabled?: boolean;
  t: Translation;
  onSave: (configuration: Record<string, unknown>) => void;
  onDirty: () => void;
};

export function BundleConfigurationPanel({ descriptor, configuration, locale, saveRequest, saveState, disabled = false, t, onSave, onDirty }: Props) {
  const submissionId = useId();
  const [data, setData] = useState(configuration);
  const [submitted, setSubmitted] = useState(false);
  const container = useRef<HTMLDivElement>(null);
  const latest = useRef({ data, onSave, onDirty });
  latest.current = { data, onSave, onDirty };
  const ajv = useMemo(() => new Ajv({ allErrors: true, strict: false }), []);
  const validate = useMemo(() => ajv.compile(descriptor.schema), [ajv, descriptor.schema]);
  const translate = useMemo(() => createTranslator((key, fallback) => descriptor.translations[locale][key] ?? fallback), [descriptor.translations, locale]);
  useEffect(() => {
    if (saveRequest === 0) return;
    setSubmitted(true);
    if (validate(latest.current.data)) latest.current.onSave(latest.current.data);
    else {
      reportError(t.serviceConfigurationInvalid, { locale, observationKey: `form:${submissionId}:${saveRequest}` });
      requestAnimationFrame(() => container.current?.querySelector(".service-config__field-error, .service-config__validation-summary")?.scrollIntoView({ block: "nearest" }));
    }
  }, [saveRequest, validate]);
  return <div className="bundle-configuration-panel" ref={container}>
    <JsonForms schema={descriptor.schema} uischema={descriptor.uiSchema} data={data} renderers={renderers} ajv={ajv} readonly={disabled || saveState === "saving"} i18n={{ locale, translate, translateError: error => validationMessage(error, t) }} onChange={({ data: changed }) => {
      if (!changed || typeof changed !== "object" || Array.isArray(changed) || JSON.stringify(changed) === JSON.stringify(latest.current.data)) return;
      latest.current.data = changed;
      setData(changed);
      latest.current.onDirty();
    }} />
    {submitted && !validate(data) && <p className="service-config__validation-summary" role="alert">{t.serviceConfigurationInvalid}</p>}
  </div>;
}
