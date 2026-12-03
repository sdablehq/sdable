import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { LoadingState } from "../../components/ui/LoadingState";
import type { Translation } from "../../i18n/locales";

export type CatalogReadState = { pending: boolean; error: unknown; retry: () => void };

export function CatalogReadFeedback({ read, loaded, t }: {
  read: CatalogReadState;
  loaded: boolean;
  t: Translation;
}) {
  return <>
    {read.pending && <LoadingState label={t.loading} inline={loaded} />}
    {read.error != null && <div>
      <ErrorProjection error={read.error} fallback={t.unknownError} title={t.errorTitle} />
      <ActionButton purpose="assist" onClick={read.retry} disabled={read.pending}>{t.retry}</ActionButton>
    </div>}
  </>;
}
