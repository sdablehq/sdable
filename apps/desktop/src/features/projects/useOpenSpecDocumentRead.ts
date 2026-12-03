import { useCallback, useRef, useState } from "react";
import { readProjectOpenSpecDocument } from "../../lib/desktop";
import type { OpenSpecDocumentRead } from "../../types/semantics";

type ReadState = {
  projectId: string | null;
  documents: Record<string, OpenSpecDocumentRead>;
};

const EMPTY: Record<string, OpenSpecDocumentRead> = {};

export function useOpenSpecDocumentReads(projectId: string | null) {
  const [state, setState] = useState<ReadState>(() => ({ projectId, documents: {} }));
  const stateRef = useRef(state);
  stateRef.current = state;
  const currentProject = useRef(projectId);
  currentProject.current = projectId;
  const inFlight = useRef(new Map<string, Promise<void>>());

  const request = useCallback((key: string, retry: boolean) => {
    const id = projectId;
    if (!id) return Promise.resolve();
    const identity = `${id}\u0000${key}`;
    const pendingRead = inFlight.current.get(identity);
    if (pendingRead) return pendingRead;
    const current = stateRef.current.projectId === id ? stateRef.current.documents[key] : undefined;
    if (!retry && (current?.value || current?.loading)) return Promise.resolve();
    setState(previous => ({
      projectId: id,
      documents: {
        ...(previous.projectId === id ? previous.documents : EMPTY),
        [key]: { value: retry ? null : current?.value ?? null, loading: true, error: null },
      },
    }));
    let pending: Promise<void>;
    pending = readProjectOpenSpecDocument(id, key)
      .then(value => {
        if (currentProject.current !== id) return;
        setState(previous => previous.projectId !== id ? previous : {
          projectId: id,
          documents: { ...previous.documents, [key]: { value, loading: false, error: null } },
        });
      })
      .catch(error => {
        if (currentProject.current !== id) return;
        setState(previous => previous.projectId !== id ? previous : {
          projectId: id,
          documents: { ...previous.documents, [key]: { value: null, loading: false, error } },
        });
      });
    inFlight.current.set(identity, pending);
    void pending.finally(() => {
      if (inFlight.current.get(identity) === pending) inFlight.current.delete(identity);
    });
    return pending;
  }, [projectId]);

  const read = useCallback((key: string) => request(key, false), [request]);
  const retry = useCallback((key: string) => request(key, true), [request]);
  return {
    documents: state.projectId === projectId ? state.documents : EMPTY,
    read,
    retry,
  };
}
