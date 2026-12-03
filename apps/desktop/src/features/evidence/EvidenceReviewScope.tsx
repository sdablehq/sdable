import { createContext, useContext, type ReactNode } from "react";
import type { Locale } from "../../i18n/locales";
import { useEvidenceReviews } from "./useEvidenceReviews";
import "./EvidenceReview.scss";

type Scope = {
  projectId: string; changeId: string | null; revision: number; locale: Locale;
  directory: ReturnType<typeof useEvidenceReviews>;
  canNavigateRequirement?: ((changeId: string, requirementKey: string) => boolean) | undefined;
  onNavigateRequirement?: ((changeId: string, requirementKey: string) => void) | undefined;
};
const ReviewScope = createContext<Scope | null>(null);
export const useEvidenceReviewScope = () => useContext(ReviewScope);

export function EvidenceReviewScope({ projectId, changeId, revision, locale, canNavigateRequirement, onNavigateRequirement, children }: {
  projectId: string; changeId: string | null; revision: number; locale: Locale; canNavigateRequirement?: (changeId: string, requirementKey: string) => boolean; onNavigateRequirement?: (changeId: string, requirementKey: string) => void; children: ReactNode;
}) {
  const directory = useEvidenceReviews(projectId, changeId, revision, locale === "zh-CN" ? "无法读取证明复核记录" : "Proof review records could not be read");
  return <ReviewScope.Provider value={{ projectId, changeId, revision, locale, directory, canNavigateRequirement, onNavigateRequirement }}>
    {children}
  </ReviewScope.Provider>;
}
