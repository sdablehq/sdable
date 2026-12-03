import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { ActionButton } from "../../components/ui/ActionButton";
import { ChevronDownIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";

type LoadMoreQuery = {
  hasMore: boolean;
  canLoadMore: boolean;
  loadingMore: boolean;
  loadMoreError: unknown;
  loadMore: () => void;
  retryLoadMore: () => void;
};

export function ChangeLoadMore({ query, t }: { query: LoadMoreQuery; t: Translation }) {
  if (query.loadMoreError != null) return <div className="change-load-more__error" role="status">
    <ErrorProjection compact error={query.loadMoreError} fallback={t.unknownError} />
    <ActionButton purpose="assist" onClick={query.retryLoadMore}>{t.changePageRetry}</ActionButton>
  </div>;
  if (!query.hasMore) return null;
  return <ActionButton purpose="assist"
    type="button"
    className="change-load-more"
    disabled={!query.canLoadMore}
    busy={query.loadingMore}
    onClick={query.loadMore}
  >
    {query.loadingMore
      ? <><span className="change-load-more__spinner" aria-hidden="true" />{t.loadMoreLoading}</>
      : <><ChevronDownIcon aria-hidden="true" size={13} />{t.loadMore}</>}
  </ActionButton>;
}
