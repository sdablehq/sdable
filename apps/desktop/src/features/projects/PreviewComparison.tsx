import { PreviewAnnotation } from "./previewAnnotation";
import { useContext, useEffect, useState } from "react";
import { type Locale, locales } from "../../i18n/locales";
import { readReworkReviewBasis, type ReworkReviewBasis } from "../../lib/changeOperationReads";
import type { Change, ChangeSummary } from "../../types/change";
import { DefinitionReferences, LegacyScopeRead } from "./DefinitionReferences";
import { ChangeReviewEditor } from "./ChangeReviewEditor";

export function PreviewComparison({
  change,
  locale,
  onRework,
  discuss,
  explore,
}: {
  change: Change;
  locale: Locale;
  onRework: (change: ChangeSummary) => Promise<void>;
  discuss: () => void;
  explore: () => void;
}) {
  const preview = useContext(PreviewAnnotation);
  const [basis, setBasis] = useState<ReworkReviewBasis>();
  const { projectId, id, stage, candidateBasis, revision } = change;
  useEffect(() => {
    if (stage !== "Ready") return;
    let active = true;
    void readReworkReviewBasis(projectId, id)
      .then((next) => {
        if (active && next.candidateBasis === candidateBasis && next.stage === "Ready") setBasis(next);
      })
      .catch(() => {
        if (active) setBasis(undefined);
      });
    return () => {
      active = false;
    };
  }, [projectId, id, stage, candidateBasis, revision]);
  return (
    <>
      <DefinitionReferences project={projectId} items={change.definitionDocuments?.references} zh={locale === "zh-CN"} />
      {change.legacyScope && <LegacyScopeRead project={projectId} legacyScope={change.legacyScope} zh={locale === "zh-CN"} />}
      {stage === "Ready" && (
        <ChangeReviewEditor
          change={change}
          t={locales[locale]}
          basis={basis}
          requirements={change.requirements}
          dialogOpen={false}
          onRework={onRework}
          renderRequirement={() => null}
          inline
          alternatives={{ discuss: preview?.discuss ? () => preview.discuss?.() : discuss, explore }}
        />
      )}
    </>
  );
}
