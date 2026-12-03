import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import {
  beginPreviewView,
  endPreviewActivity,
  isDesktopShellAvailable,
  openPreviewBrowser,
  sendPreviewBrowserInput,
  subscribePreviewBrowserView,
  takeoverPreviewBrowser,
} from "../../../lib/desktop";
import type {
  PreviewBrowserInput,
  PreviewBrowserInputResult,
  PreviewBrowserTarget,
  PreviewBrowserView,
} from "@sdable/preview-contracts/browser-protocol";

type Connection = "connecting" | "connected" | "disconnected";

function newerView(previous: PreviewBrowserView | null, next: PreviewBrowserView): PreviewBrowserView {
  if (previous && next.viewRevision < previous.viewRevision) return previous;
  if (!previous || previous.pageId !== next.pageId || previous.viewRevision !== next.viewRevision) return next;
  if (!next.frame) return previous.frame ? { ...next, frame: previous.frame } : next;
  if (previous.frame && next.frame.sequence < previous.frame.sequence) return { ...next, frame: previous.frame };
  return next;
}

export function usePreviewBrowserSession(projectId: string, attemptId: string, serviceId: string, visible: boolean) {
  const [connection, setConnection] = useState<Connection>("connecting");
  const [view, setView] = useState<PreviewBrowserView | null>(null);
  const [error, setError] = useState<unknown>(null);
  const [inputError, setInputError] = useState<unknown>(null);
  const [takingOver, setTakingOver] = useState(false);
  const [reconnectRevision, setReconnectRevision] = useState(0);
  const [visited, setVisited] = useState(visible);
  const [displayLease, setDisplayLease] = useState<string | null>(null);
  const leaseRef = useRef<string | null>(null);
  const inputGenerationRef = useRef(0);
  const takeoverRequestRef = useRef(0);
  const viewRef = useRef<PreviewBrowserView | null>(null);
  const connectionRef = useRef<Connection>("connecting");
  const scopeRef = useRef({ projectId, attemptId, serviceId });
  scopeRef.current = { projectId, attemptId, serviceId };

  const admit = useCallback((next: PreviewBrowserView) => {
    const merged = newerView(viewRef.current, next);
    if (viewRef.current && (viewRef.current.pageId !== merged.pageId || viewRef.current.viewRevision !== merged.viewRevision)) {
      inputGenerationRef.current += 1;
    }
    viewRef.current = merged;
    setView(merged);
  }, []);

  const invalidateInput = useCallback(() => { inputGenerationRef.current += 1; }, []);
  const inputGeneration = useCallback(() => inputGenerationRef.current, []);

  useEffect(() => { if (visible) setVisited(true); }, [visible]);

  useEffect(() => {
    if (!visited) return;
    let active = true;
    let lease: string | null = null;
    const scope = { projectId, attemptId, serviceId };
    leaseRef.current = null;
    setDisplayLease(null);
    takeoverRequestRef.current += 1;
    invalidateInput();
    viewRef.current = null;
    setView(null);
    setError(null);
    setInputError(null);
    setTakingOver(false);
    setConnection("connecting");
    connectionRef.current = "connecting";
    if (!isDesktopShellAvailable()) {
      setError(new Error("Web Preview requires the desktop application"));
      setConnection("disconnected");
      connectionRef.current = "disconnected";
      return () => { active = false; };
    }

    void (async () => {
      try {
        lease = await beginPreviewView(scope.projectId, scope.attemptId, scope.serviceId);
        if (!active) {
          await endPreviewActivity(scope.projectId, scope.attemptId, lease, scope.serviceId);
          return;
        }
        leaseRef.current = lease;
        await openPreviewBrowser(scope.projectId, scope.attemptId, scope.serviceId, lease);
        if (!active) return;
        setDisplayLease(lease);
      } catch (failure) {
        if (!active) return;
        connectionRef.current = "disconnected";
        setConnection("disconnected");
        setError(failure);
      }
    })();

    return () => {
      active = false;
      takeoverRequestRef.current += 1;
      invalidateInput();
      if (leaseRef.current === lease) leaseRef.current = null;
      if (lease) void endPreviewActivity(scope.projectId, scope.attemptId, lease, scope.serviceId).catch(() => undefined);
    };
  }, [projectId, attemptId, serviceId, reconnectRevision, invalidateInput, visited]);

  useLayoutEffect(() => {
    if (!visible || !displayLease || leaseRef.current !== displayLease || connectionRef.current === "disconnected") return;
    connectionRef.current = "connecting";
    setConnection("connecting");
    const stop = subscribePreviewBrowserView(projectId, attemptId, serviceId, displayLease, next => {
      admit(next);
      connectionRef.current = "connected";
      setConnection("connected");
    }, failure => {
      invalidateInput();
      connectionRef.current = "disconnected";
      setConnection("disconnected");
      setError(failure);
      stop();
    });
    return () => {
      stop();
      invalidateInput();
      takeoverRequestRef.current += 1;
      setTakingOver(false);
      if (connectionRef.current !== "disconnected") {
        connectionRef.current = "connecting";
        setConnection("connecting");
      }
    };
  }, [projectId, attemptId, serviceId, visible, displayLease, admit, invalidateInput]);

  const input = useCallback(async (target: PreviewBrowserTarget, action: PreviewBrowserInput, generation: number): Promise<PreviewBrowserInputResult> => {
    const lease = leaseRef.current;
    const scope = scopeRef.current;
    if (!lease || connectionRef.current !== "connected") throw new Error("Preview display is disconnected; reconnect before input");
    try {
      const result = await sendPreviewBrowserInput(scope.projectId, scope.attemptId, scope.serviceId, lease, target, action);
      if (generation === inputGenerationRef.current && leaseRef.current === lease && scopeRef.current.projectId === scope.projectId && scopeRef.current.attemptId === scope.attemptId && scopeRef.current.serviceId === scope.serviceId) {
        setInputError(null);
        admit(result.view);
      }
      return result;
    } catch (failure) {
      if (generation === inputGenerationRef.current && leaseRef.current === lease) setInputError(failure);
      throw failure;
    }
  }, [admit]);

  const takeover = useCallback(async () => {
    const lease = leaseRef.current;
    const scope = scopeRef.current;
    if (!lease || connectionRef.current !== "connected") throw new Error("Preview display is disconnected; reconnect before takeover");
    const request = ++takeoverRequestRef.current;
    setTakingOver(true);
    try {
      await takeoverPreviewBrowser(scope.projectId, scope.attemptId, scope.serviceId, lease);
      if (leaseRef.current !== lease || request !== takeoverRequestRef.current) return;
      const observed = await openPreviewBrowser(scope.projectId, scope.attemptId, scope.serviceId, lease);
      if (leaseRef.current !== lease || request !== takeoverRequestRef.current) return;
      setInputError(null);
      admit(observed);
    } catch (failure) {
      if (leaseRef.current === lease && request === takeoverRequestRef.current) setInputError(failure);
      throw failure;
    } finally {
      if (leaseRef.current === lease && request === takeoverRequestRef.current) setTakingOver(false);
    }
  }, [admit]);

  return {
    connection,
    view,
    error,
    inputError,
    takingOver,
    reconnect: () => { takeoverRequestRef.current += 1; invalidateInput(); setReconnectRevision((value) => value + 1); },
    invalidateInput,
    inputGeneration,
    input,
    takeover,
  };
}
