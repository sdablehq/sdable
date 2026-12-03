import type { Locale } from "../../i18n/locales";
import { redactDiagnosticText } from "../../lib/errors";
import { DisclosureSummary } from "./Disclosure";

export function SourceExplanation({ text, locale }: { text: string | null | undefined; locale: Locale }) {
  if (!text) return null;
  return <details>
    <DisclosureSummary>{locale === "zh-CN" ? "原始说明" : "Original explanation"}</DisclosureSummary>
    <pre>{redactDiagnosticText(text)}</pre>
  </details>;
}
