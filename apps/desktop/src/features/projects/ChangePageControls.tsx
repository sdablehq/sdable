import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Translation } from "../../i18n/locales";
import type { useChangeQueryPage } from "./useChangeQueryPage";
import { ActionButton } from "../../components/ui/ActionButton";
export function ChangePageControls({ query, t, showInlineStatus = true }: { query: Omit<ReturnType<typeof useChangeQueryPage>, "page"> & { page: { nextCursor: string | null } | null }; t: Translation; showInlineStatus?: boolean }) {
  const initialLoading = showInlineStatus && query.loading && !query.page;
  const stale = showInlineStatus && Boolean(query.page) && Boolean(query.updated || query.error);
  const first = query.hasPrevious || Boolean(query.updated && !query.loading && !query.canPaginate && query.page?.nextCursor);
  const next = Boolean(query.page?.nextCursor);
  if (!stale && !query.error && !initialLoading && !first && !next) return null;
  return <div className="change-page-controls" aria-live="polite" aria-busy={query.loading}>
    {stale && <small>{t.changePageStale}</small>}
    {query.error && <div role="alert"><ErrorProjection compact error={query.error} fallback={t.unknownError} /><ActionButton purpose="assist" onClick={query.retry}>{t.changePageRetry}</ActionButton></div>}
    {initialLoading && <small>{t.loading}</small>}
    <div>{first && <ActionButton purpose="assist" disabled={query.loading} onClick={query.first}>{t.firstChangePage}</ActionButton>}{next && <ActionButton purpose="assist" disabled={!query.canPaginate} onClick={query.next}>{t.nextChangePage}</ActionButton>}</div>
  </div>;
}
