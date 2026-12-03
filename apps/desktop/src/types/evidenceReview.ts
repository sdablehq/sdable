import type { Requirement } from "./change.ts";
import type { EvidenceBinding, EvidenceRecord } from "./evidence.ts";

export interface ReviewPreviewConfiguredService {
  serviceId: string;
  name: string;
  presentation: string | null;
}

export interface ReviewPreviewContext {
  availability: "available" | "unavailable" | "unknown";
  reason: string | null;
  diagnostic: unknown | null;
  services: Array<{
    serviceId: string;
    name: string;
    availability: ReviewPreviewContext["availability"];
    presentation: string | null;
    state: string | null;
    error: string | null;
    diagnostic: unknown | null;
  }>;
  projectServices: ReviewPreviewConfiguredService[] | null;
  selection: {
    source: "resolved" | "frozen";
    selectedServiceIds: string[];
    effectiveServices: ReviewPreviewConfiguredService[];
    basisDigest: string | null;
  } | null;
}

export interface EvidenceReviewSummary {
  projectId: string;
  changeId: string;
  reviewSessionId: string;
  executionId: string;
  createdAtMs: number | null;
  status: "working" | "incomplete" | "approved" | "changesRequested" | "failed";
  codebase: { approved: boolean; summary: string | null; reason: string } | null;
  applicability: { state: "current" | "historical" | "unknown"; reason: string | null };
  requirementKeys: string[];
  approvedCount: number;
  requirementCount: number;
}

export interface EvidenceReviewPage {
  revision: number;
  reviews: EvidenceReviewSummary[];
  nextCursor: string | null;
  codeReview: EvidenceReviewSummary | null;
  reviewInProgress: boolean;
}

export interface EvidenceReviewDetail extends EvidenceReviewSummary {
  continuation: { canContinue: boolean; reason: string | null; diagnostic?: unknown; active: boolean; stopRequested: boolean; recoveryAvailable: boolean };
  policyDigest: string;
  materialBasis: string;
  requirements: Requirement[];
  evidence: EvidenceRecord[];
  bindings: EvidenceBinding[];
  verdicts: Array<{ requirementKey: string; approved: boolean; summary: string | null; reason: string; evidenceFeedback: Array<{ bindingId: string; reason: string }> }> | null;
  historicalBindingVerdicts: Array<{ bindingId: string; approved: boolean; reason: string }> | null;
  previewContext: ReviewPreviewContext | null;
  failure: string | null;
  failureDiagnostic: unknown | null;
}
