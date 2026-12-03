import type { Locale } from "../../i18n/locales";
import type { ServiceBundleReference } from "../../types/runtime";

export function PreviewCaptureSource({ serviceId, bundle, locale }: {
  serviceId: string; bundle: ServiceBundleReference | null; locale: Locale;
}) {
  return <small title={bundle ? `SHA-256 ${bundle.digest}` : undefined}>
    {serviceId} · {bundle ? `${bundle.id}@${bundle.version}` : (locale === "zh-CN" ? "来源版本未知" : "Source version unknown")}
  </small>;
}
