import { useEffect } from "react";
import type { PermissionAttention } from "../../types/agentInteraction";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { getProjectionSignal, subscribeProjectionSignals } from "../../actions/subscriptions";
import { getAgentPermissionAttention, isDesktopShellAvailable } from "../../lib/desktop";
import { reportError } from "../../lib/errorReporting";
import { createProjectionRead } from "../../state/projectionRead";

let stopSignals: (() => void) | null = null;
let attentionVersion = 0;
let focusListening = false;
let consumers = 0;
let requests = 0;
function onFocus() { void refreshPermissionAttention().catch(() => undefined); }

const attentionRead = createProjectionRead(
  () => { const version = attentionVersion; return getAgentPermissionAttention().then(items => ({ items, version })); },
  ({ items, version }) => {
    if (version !== attentionVersion) return;
    applicationStore.setState({ permissionAttention: { items, error: null } });
  },
  error => {
    applicationStore.setState(state => ({ permissionAttention: { ...state.permissionAttention, error } }));
    reportError(error);
    throw error;
  },
  () => {
    requests++;
    observeAttention();
    return () => { requests--; releaseAttention(); };
  },
);
export function refreshPermissionAttention(): Promise<void> {
  return isDesktopShellAvailable() ? attentionRead.refresh() : Promise.resolve();
}

export function applyPermissionAttention(items: PermissionAttention[], projectId?: string) {
  attentionVersion += 1;
  const current = applicationStore.getState().permissionAttention;
  const next = projectId ? [...current.items.filter(item => item.projectId !== projectId), ...items] : items;
  if (current.items === next) return;
  applicationStore.setState({ permissionAttention: { items: next, error: null } });
}
function observeAttention() {
  if (!focusListening) { window.addEventListener("focus", onFocus); focusListening = true; }
  if (!stopSignals) {
    stopSignals = subscribeProjectionSignals(() => {
      const signal = getProjectionSignal();
      if (signal.domain === null || signal.domain === "session" || signal.reason === "visibility" || signal.reason === "initial") void refreshPermissionAttention().catch(() => undefined);
    });
  }
}
function releaseAttention() {
  if (consumers || requests) return;
  stopSignals?.(); stopSignals = null;
  window.removeEventListener("focus", onFocus); focusListening = false;
}
function acquireAttention() {
  consumers++;
  observeAttention();
  if (consumers === 1) void refreshPermissionAttention().catch(() => undefined);
  return () => { consumers--; releaseAttention(); };
}

export function usePermissionAttentionStatus(active = true) {
  const state = useApplicationStore(data => data.permissionAttention);
  useEffect(() => {
    if (!active) return;
    return acquireAttention();
  }, [active]);
  return state;
}
export function usePermissionAttention() { return usePermissionAttentionStatus().items; }
