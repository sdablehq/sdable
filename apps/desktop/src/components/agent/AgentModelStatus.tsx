import type { AgentInitializationState, AgentModelDiscovery } from "../../types/session";
import { ActionButton } from "../ui/ActionButton";
import { ErrorProjection } from "../ui/ErrorProjection";
import { errorLocale } from "../../lib/errors";
import { agentModelAdmission } from "./agentSendAdmission";

export function AgentModelStatus({ initializationState, discovery, loadingLabel, failureLabel, authenticationLabel, retryLabel, onRetry }: {
  initializationState?: AgentInitializationState | undefined;
  discovery?: AgentModelDiscovery | undefined;
  loadingLabel: string;
  failureLabel: string;
  authenticationLabel?: string | undefined;
  retryLabel?: string | undefined;
  onRetry?: (() => void) | undefined;
}) {
  if (initializationState === "authenticationRequired" || discovery?.state === "authenticationRequired") return <div className="agent-model-selection__status agent-model-selection--composer" role="status">
    <span>{authenticationLabel ?? "Authentication required"}</span>
    {discovery?.detail && <details><summary>{errorLocale() === "zh-CN" ? "查看详情" : "View details"}</summary><pre>{discovery.detail}</pre></details>}
    {onRetry && <ActionButton purpose="assist" onClick={onRetry}>{retryLabel}</ActionButton>}
  </div>;
  if (initializationState === "failed" || discovery?.state === "failed") return <div className={`agent-model-selection__status agent-model-selection--composer${initializationState === "failed" ? " agent-model-selection__status--initialization-failed" : ""}`} role="alert">
    {discovery?.diagnostic || discovery?.detail
      ? <ErrorProjection error={discovery.diagnostic ?? discovery.detail} compact announce={false} title={failureLabel} fallback={failureLabel}
          {...(!discovery.diagnostic ? { summary: failureLabel } : {})} />
      : <span className="agent-model-selection__failure-message">{failureLabel}</span>}
    {onRetry && <ActionButton purpose="assist" onClick={onRetry}>{retryLabel}</ActionButton>}
  </div>;
  if (!agentModelAdmission(initializationState, discovery) && initializationState !== "unconfigured") return <span className="agent-model-selection__status agent-model-selection--composer" role="status" aria-busy="true">{loadingLabel}</span>;
  return null;
}
