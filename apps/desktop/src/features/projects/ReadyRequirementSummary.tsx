import { createContext, useContext, useEffect, useMemo, useRef, useState } from "react";
import { readReadyRequirementSummaries } from "../../lib/desktop";
import type { BoardChange } from "../../types/change";
import type { ChangeRequirementSummary, RequirementSummary } from "../../types/projection";
import type { Locale } from "../../i18n/locales";
import { ActionButton } from "../../components/ui/ActionButton";
import { CancelledIcon, CheckCircleIcon, CircleHintIcon } from "../../components/ui/icons";
import "./readyRequirementSummary.scss";

type ReadySummaryIdentity = { revision: number; candidateBasis: string | null; reviewRevision: number };
export type ReadySummaryView =
  | (ReadySummaryIdentity & { status: "loading" })
  | (ReadySummaryIdentity & { status: "ready"; summary: RequirementSummary })
  | (ReadySummaryIdentity & { status: "unavailable" })
  | (ReadySummaryIdentity & { status: "error"; error: unknown });

export type ReadySummaryContextValue = {
  viewFor: (change: Pick<BoardChange, "id" | "revision"> & { candidateBasis?: string | null | undefined; reviewRevision?: number | undefined }) => ReadySummaryView;
  retry: (change: Pick<BoardChange, "id" | "revision"> & { candidateBasis?: string | null | undefined; reviewRevision?: number | undefined }) => void;
};

export const ReadyRequirementSummaryContext = createContext<ReadySummaryContextValue | null>(null);

type CardIdentity = {
  changeId: string;
  revision: number;
  candidateBasis: string | null;
  reviewRevision: number;
};

const normalize = (card: {
  changeId: string;
  revision: number;
  candidateBasis?: string | null | undefined;
  reviewRevision?: number | undefined;
}): CardIdentity => ({
  changeId: card.changeId,
  revision: card.revision,
  candidateBasis: card.candidateBasis ?? null,
  reviewRevision: card.reviewRevision ?? 0,
});

const identityKey = (projectId: string, card: CardIdentity) =>
  `${projectId}:${card.changeId}:${card.revision}:${card.reviewRevision}:${card.candidateBasis ?? ""}`;

const sameIdentity = (
  left: Pick<CardIdentity, "revision" | "candidateBasis" | "reviewRevision">,
  right: Pick<CardIdentity, "revision" | "candidateBasis" | "reviewRevision">,
) =>
  left.revision === right.revision
  && left.candidateBasis === right.candidateBasis
  && left.reviewRevision === right.reviewRevision;

const copy = {
  "zh-CN": {
    label: "验收项摘要",
    loading: "正在读取验收项摘要…",
    unknown: "验收项摘要未知",
    error: "验收项摘要读取失败",
    retry: "重试",
    approved: "已通过",
    notApproved: "未通过",
    unverified: "未验证",
  },
  "en-US": {
    label: "Requirement summary",
    loading: "Reading requirement summary…",
    unknown: "Requirement summary unknown",
    error: "Could not read requirement summary",
    retry: "Retry",
    approved: "Approved",
    notApproved: "Not approved",
    unverified: "Unverified",
  },
} as const;

export function useReadyRequirementSummaries(
  projectId: string,
  cards: readonly {
    changeId: string;
    revision: number;
    candidateBasis?: string | null | undefined;
    reviewRevision?: number | undefined;
  }[],
  enabled: boolean,
): ReadySummaryContextValue {
  const [entries, setEntries] = useState<Record<string, ReadySummaryView>>({});
  const [retryNonce, setRetryNonce] = useState(0);
  const normalized = cards.map(normalize);
  const cardsRef = useRef(normalized);
  cardsRef.current = normalized;
  const pendingRef = useRef(new Map<string, number>());
  const requestedRef = useRef(new Set<string>());
  const mountedRef = useRef(true);
  const tokenRef = useRef(0);

  useEffect(() => {
    mountedRef.current = true;
    return () => { mountedRef.current = false; };
  }, []);

  useEffect(() => {
    pendingRef.current.clear();
    requestedRef.current.clear();
    setEntries({});
  }, [projectId]);

  const requiredKey = useMemo(
    () => enabled ? normalized.map(card => `${card.changeId}:${card.revision}:${card.reviewRevision}:${card.candidateBasis ?? ""}`).join("|") : "",
    [cards, enabled],
  );

  useEffect(() => {
    if (!enabled || !requiredKey) return;
    const missing = cardsRef.current.filter(card => !requestedRef.current.has(identityKey(projectId, card)));
    if (!missing.length) return;
    const requested = missing.map(card => ({ ...card }));
    const tokens = new Map<string, number>();
    for (const card of requested) {
      const key = identityKey(projectId, card);
      requestedRef.current.add(key);
      const token = ++tokenRef.current;
      pendingRef.current.set(key, token);
      tokens.set(key, token);
    }
    setEntries(current => {
      const next = { ...current };
      for (const card of requested) {
        const prior = next[card.changeId];
        if (prior && sameIdentity(prior, card) && prior.status !== "error") continue;
        next[card.changeId] = {
          status: "loading", revision: card.revision, candidateBasis: card.candidateBasis, reviewRevision: card.reviewRevision,
        };
      }
      return next;
    });
    const currentCard = (changeId: string) => cardsRef.current.find(card => card.changeId === changeId);
    const isCurrent = (card: CardIdentity) => {
      const key = identityKey(projectId, card);
      const current = currentCard(card.changeId);
      return mountedRef.current && pendingRef.current.get(key) === tokens.get(key)
        && current !== undefined && sameIdentity(current, card);
    };
    const forgetStale = (key: string, token: number | undefined) => {
      if (token !== undefined && pendingRef.current.get(key) === token) {
        pendingRef.current.delete(key);
        requestedRef.current.delete(key);
      }
    };
    void (async () => {
      for (let start = 0; start < requested.length; start += 100) {
        const chunk = requested.slice(start, start + 100);
        let values: ChangeRequirementSummary[];
        try {
          const response = await readReadyRequirementSummaries(projectId, chunk.map(card => card.changeId));
          if (!Array.isArray(response)) throw new Error("Requirement summary response is invalid");
          values = response;
        } catch (error) {
          for (const card of chunk) {
            const key = identityKey(projectId, card);
            if (!isCurrent(card)) {
              forgetStale(key, tokens.get(key));
              continue;
            }
            pendingRef.current.delete(key);
            setEntries(current => {
              const prior = current[card.changeId];
              return prior && sameIdentity(prior, card)
                ? { ...current, [card.changeId]: { status: "error", error, revision: card.revision, candidateBasis: card.candidateBasis, reviewRevision: card.reviewRevision } }
                : current;
            });
          }
          continue;
        }
        const found = new Map(values.map(item => [item.changeId, item]));
        for (const card of chunk) {
          const key = identityKey(projectId, card);
          if (!isCurrent(card)) {
            forgetStale(key, tokens.get(key));
            continue;
          }
          pendingRef.current.delete(key);
          const value = found.get(card.changeId);
          const matchesCandidate = value !== undefined
            && value.revision === card.revision
            && value.reviewRevision === card.reviewRevision
            && (value.candidateBasis ?? null) === card.candidateBasis;
          const next: ReadySummaryView = matchesCandidate && value.summary
            ? { status: "ready", summary: value.summary, revision: card.revision, candidateBasis: card.candidateBasis, reviewRevision: card.reviewRevision }
            : { status: "unavailable", revision: card.revision, candidateBasis: card.candidateBasis, reviewRevision: card.reviewRevision };
          setEntries(current => {
            const prior = current[card.changeId];
            return prior && sameIdentity(prior, card) ? { ...current, [card.changeId]: next } : current;
          });
        }
      }
    })();
  }, [projectId, requiredKey, enabled, retryNonce]);

  const value = useMemo<ReadySummaryContextValue>(() => ({
    viewFor: change => {
      const identity = normalize({ changeId: change.id, revision: change.revision, candidateBasis: change.candidateBasis, reviewRevision: change.reviewRevision });
      const entry = entries[change.id];
      return entry && sameIdentity(entry, identity)
        ? entry
        : { status: "loading", revision: identity.revision, candidateBasis: identity.candidateBasis, reviewRevision: identity.reviewRevision };
    },
    retry: change => {
      const identity = normalize({ changeId: change.id, revision: change.revision, candidateBasis: change.candidateBasis, reviewRevision: change.reviewRevision });
      const key = identityKey(projectId, identity);
      requestedRef.current.delete(key);
      pendingRef.current.delete(key);
      setEntries(current => {
        const prior = current[change.id];
        return prior && sameIdentity(prior, identity)
          ? { ...current, [change.id]: { status: "loading", revision: identity.revision, candidateBasis: identity.candidateBasis, reviewRevision: identity.reviewRevision } }
          : current;
      });
      setRetryNonce(nonce => nonce + 1);
    },
  }), [entries, projectId]);

  return value;
}

export function ReadyRequirementSummaryCard({ change, locale }: {
  change: Pick<BoardChange, "id" | "revision" | "stage" | "candidateBasis" | "reviewRevision">;
  locale: Locale;
}) {
  const summaries = useContext(ReadyRequirementSummaryContext);
  if (!summaries || change.stage !== "Ready") return null;
  const text = copy[locale];
  const view = summaries.viewFor(change);
  if (view.status === "loading") {
    return <section className="board-card__requirement-summary" role="status" aria-label={text.label}>
      <span className="board-card__requirement-summary-state">{text.loading}</span>
    </section>;
  }
  if (view.status === "unavailable") {
    return <section className="board-card__requirement-summary" aria-label={text.label}>
      <span className="board-card__requirement-summary-state">{text.unknown}</span>
    </section>;
  }
  if (view.status === "error") {
    return <section className="board-card__requirement-summary" role="alert" aria-label={text.label}>
      <span className="board-card__requirement-summary-state">{text.error}</span>
      <ActionButton purpose="assist" className="board-card__requirement-summary-retry"
        onClick={() => summaries.retry(change)}>{text.retry}</ActionButton>
    </section>;
  }
  const { approved, notApproved, unverified } = view.summary;
  return <section className="board-card__requirement-summary" aria-label={`${text.label}: ${text.approved} ${approved} · ${text.notApproved} ${notApproved} · ${text.unverified} ${unverified}`}>
    <div className="board-card__requirement-summary-counts">
      <span className="board-card__requirement-summary-count" data-readiness="approved">
        <CheckCircleIcon size={13} aria-hidden="true" /><span>{text.approved}</span><strong>{approved}</strong>
      </span>
      <span className="board-card__requirement-summary-count" data-readiness="notApproved">
        <CancelledIcon size={13} aria-hidden="true" /><span>{text.notApproved}</span><strong>{notApproved}</strong>
      </span>
      <span className="board-card__requirement-summary-count" data-readiness="unverified">
        <CircleHintIcon size={13} aria-hidden="true" /><span>{text.unverified}</span><strong>{unverified}</strong>
      </span>
    </div>
  </section>;
}
