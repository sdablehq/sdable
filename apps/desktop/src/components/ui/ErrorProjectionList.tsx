import type { Locale } from "../../i18n/locales";
import { collectErrorOccurrences } from "../../lib/errors";
import { ErrorProjection } from "./ErrorProjection";

type Props = {
  errors: readonly unknown[];
  locale?: Locale;
  fallback?: string;
  title?: string;
  compact?: boolean;
};

export function ErrorProjectionList({ errors, ...projectionProps }: Props) {
  return <>{collectErrorOccurrences(errors).map(entry => <ErrorProjection
    {...projectionProps}
    key={entry.key}
    error={entry.error}
    additionalDiagnostics={entry.observations}
  />)}</>;
}
