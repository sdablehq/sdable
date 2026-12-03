import type { Locale } from "../../i18n/locales";
import { errorLocale, redactDiagnosticText } from "../../lib/errors";
import { gitMaterialChangeMessage, type GitMaterialChange } from "../../lib/lifecycleResult";
import { DisclosureSummary } from "./Disclosure";

export function GitMaterialChangeNotice({ change, locale, announce = true, children }: {
  change: GitMaterialChange;
  locale?: Locale | undefined;
  announce?: boolean | undefined;
  children?: React.ReactNode;
}) {
  const language = errorLocale(locale);
  return <div className="notice notice--info">
    <div role={announce ? "status" : undefined}>{gitMaterialChangeMessage(language)}{children && <div>{children}</div>}</div>
    {change.detail && <details><DisclosureSummary>{language === "zh-CN" ? "查看变化详情" : "View change details"}</DisclosureSummary>
      <p>{redactDiagnosticText(change.detail)}</p>
    </details>}
  </div>;
}
