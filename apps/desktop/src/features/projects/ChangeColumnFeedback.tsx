import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import type { Translation } from "../../i18n/locales";

export function ChangeColumnFeedback({ error, retry, t }: { error: unknown; retry: () => void; t: Translation }) {
  if (error == null) return null;
  return <div className="change-column-feedback" role="status">
    <div role="alert"><ErrorProjection compact error={error} fallback={t.unknownError} /><ActionButton purpose="assist" onClick={retry}>{t.changePageRetry}</ActionButton></div>
  </div>;
}
