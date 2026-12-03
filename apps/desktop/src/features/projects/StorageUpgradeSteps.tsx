import { ProgressSteps } from "../../components/ui/ProgressSteps";
import type { Locale, Translation } from "../../i18n/locales";
import type { PreparationSnapshot } from "./useStoragePreparation";
import { storageUpgradeNodes } from "./storageUpgradeProgress";

type Props = { snapshot: PreparationSnapshot; t: Translation; locale: Locale };

export function StorageUpgradeSteps({ snapshot, t, locale }: Props) {
  return <ProgressSteps identity={snapshot.requestId} items={storageUpgradeNodes(snapshot, t, locale)}
    locale={locale} label={t.storagePreparationTitle(snapshot.projectId ? t.storageProjects : t.storageApplication)} />;
}
