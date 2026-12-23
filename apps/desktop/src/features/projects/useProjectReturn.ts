import { useEffect, useRef, useState } from "react";
import { applicationStore } from "../../state/application/applicationStore";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import {
  closeProjectActivation,
  retryProjectActivationClose,
} from "../../lib/desktop";
import type { Project } from "../../types/project";
import type { PreparationSnapshot } from "../../types/storage";
import { publishProjectPreparation, readProjectPreparation } from "./useStoragePreparation";

export type ProjectReturnState = {
  projectId: string;
  projectName: string;
  sourcePath: string;
  managementPath: string;
  activationRequestId: string;
  requestId: string;
  generation: number;
  startedAtMs: number;
  starting: boolean;
  commandError: unknown | null;
  readError: unknown | null;
};

type Options = {
  selectedProjectId: string | null;
  getSelectedProjectId: () => string | null;
  selectProject: (project: Project | null) => void;
};

export function projectReturnClosed(snapshot: PreparationSnapshot, activationRequestId: string) {
  return snapshot.requestId === activationRequestId
    && snapshot.status === "closed"
    && snapshot.lifecyclePhase === "Inactive"
    && !snapshot.projectClose?.handoff;
}

export function projectReturnSnapshotFailed(snapshot: PreparationSnapshot | null): boolean {
  return snapshot?.projectClose?.state === "failed" || snapshot?.status === "blocked";
}

export function projectReturnFailure(
  snapshot: PreparationSnapshot | null,
  commandError: unknown | null,
  readError: unknown | null,
) {
  const snapshotFailed = projectReturnSnapshotFailed(snapshot);
  const failed = commandError !== null || readError !== null || snapshotFailed;
  if (!failed) return { failed: false, errors: [] as unknown[] };
  const closeError = snapshotFailed ? snapshot?.projectClose?.error ?? snapshot?.error ?? null : null;
  const errors = [readError, closeError, commandError]
    .filter((value, index, all) => value != null && all.indexOf(value) === index);
  return { failed: true, errors };
}

function matchesProject(snapshot: PreparationSnapshot | null | undefined, project: Pick<Project, "sourcePath" | "managementPath">) {
  return Boolean(
    snapshot
    && snapshot.projectSourcePath === project.sourcePath
    && snapshot.projectManagementPath === project.managementPath,
  );
}

export function useProjectReturn({ selectedProjectId, getSelectedProjectId, selectProject }: Options) {
  const preparation = useApplicationStore(data => data.preparation);
  const [request, setRequest] = useState<ProjectReturnState | null>(null);
  const requestRef = useRef<ProjectReturnState | null>(null);
  const generation = useRef(0);
  function updateRequest(next: ProjectReturnState | null) {
    requestRef.current = next;
    setRequest(next);
  }
  function isCurrent(state: ProjectReturnState) {
    return requestRef.current?.generation === state.generation
      && getSelectedProjectId() === state.projectId;
  }

  async function issueClose(state: ProjectReturnState, retry: boolean) {
    try {
      const snapshot = await (retry ? retryProjectActivationClose : closeProjectActivation)(
        state.projectId,
        state.activationRequestId,
        state.requestId,
      );
      if (!isCurrent(state)) return;
      publishProjectPreparation(snapshot);
      const current = requestRef.current;
      if (!current || current.generation !== state.generation) return;
      const closeRequestId = snapshot.requestId === state.activationRequestId
        ? snapshot.projectClose?.requestId ?? current.requestId
        : current.requestId;
      updateRequest({
        ...current,
        requestId: closeRequestId,
        starting: false,
        commandError: null,
      });
    } catch (error) {
      if (!isCurrent(state)) return;
      const current = requestRef.current;
      if (!current || current.generation !== state.generation) return;
      updateRequest({ ...current, starting: false, commandError: error });
    }
  }

  async function resolveActivation(state: ProjectReturnState) {
    try {
      const snapshot = await readProjectPreparation(state.projectId, false);
      if (!isCurrent(state)) return;
      if (!snapshot || !matchesProject(snapshot, state) || snapshot.status !== "ready" || snapshot.lifecyclePhase !== "Active") {
        const current = requestRef.current;
        if (current?.generation === state.generation) {
          updateRequest({ ...current, starting: false, commandError: new Error("Project activation is no longer current") });
        }
        return;
      }
      const current = requestRef.current;
      if (!current || current.generation !== state.generation) return;
      const requestId = `project-return:${state.projectId}:${crypto.randomUUID()}`;
      const next: ProjectReturnState = {
        ...current,
        activationRequestId: snapshot.requestId,
        requestId,
        starting: true,
        commandError: null,
        readError: null,
      };
      updateRequest(next);
      void issueClose(next, false);
    } catch (error) {
      if (!isCurrent(state)) return;
      const current = requestRef.current;
      if (current?.generation === state.generation) {
        updateRequest({ ...current, starting: false, readError: error });
      }
    }
  }

  function beginProjectReturn(project: Project) {
    if (requestRef.current || getSelectedProjectId() !== project.id) return;
    const current = ++generation.current;
    const snapshot = applicationStore.getState().preparation.projects[project.id];
    const base: ProjectReturnState = {
      projectId: project.id,
      projectName: project.name,
      sourcePath: project.sourcePath,
      managementPath: project.managementPath,
      activationRequestId: "",
      requestId: "",
      generation: current,
      startedAtMs: Date.now(),
      starting: false,
      commandError: null,
      readError: null,
    };
    if (!snapshot || !matchesProject(snapshot, project) || snapshot.status !== "ready" || snapshot.lifecyclePhase !== "Active") {
      updateRequest(base);
      void resolveActivation(base);
      return;
    }
    const next: ProjectReturnState = {
      ...base,
      activationRequestId: snapshot.requestId,
      requestId: `project-return:${project.id}:${crypto.randomUUID()}`,
      starting: true,
    };
    updateRequest(next);
    void issueClose(next, false);
  }

  function retryProjectReturn() {
    const state = requestRef.current;
    if (!state) return;
    if (!state.activationRequestId) {
      updateRequest({ ...state, starting: false, commandError: null, readError: null });
      void resolveActivation({ ...state, starting: false, commandError: null, readError: null });
      return;
    }
    const snapshot = applicationStore.getState().preparation.projects[state.projectId];
    const existing = snapshot?.requestId === state.activationRequestId ? snapshot.projectClose : null;
    const requestId = existing?.requestId ?? state.requestId;
    const next: ProjectReturnState = {
      ...state,
      requestId,
      starting: true,
      commandError: null,
      readError: null,
    };
    updateRequest(next);
    void issueClose(next, existing?.state === "failed");
  }

  async function readProjectReturn() {
    const state = requestRef.current;
    if (!state) return;
    try {
      const snapshot = await readProjectPreparation(state.projectId);
      if (!isCurrent(state)) return;
      const current = requestRef.current;
      if (!current || current.generation !== state.generation) return;
      updateRequest({ ...current, readError: null });
      if (snapshot && current.activationRequestId && projectReturnClosed(snapshot, current.activationRequestId)) {
        updateRequest(null);
        selectProject(null);
      }
    } catch (error) {
      if (!isCurrent(state)) return;
      const current = requestRef.current;
      if (current?.generation === state.generation) updateRequest({ ...current, readError: error });
    }
  }

  useEffect(() => {
    if (!request) return;
    if (getSelectedProjectId() !== request.projectId) {
      updateRequest(null);
      return;
    }
    if (!request.activationRequestId) return;
    const snapshot = preparation.projects[request.projectId];
    if (!snapshot) return;
    if (snapshot.requestId !== request.activationRequestId) {
      // The original activation was replaced; its close receipt must not change the new selection.
      updateRequest(null);
      return;
    }
    if (projectReturnClosed(snapshot, request.activationRequestId)) {
      updateRequest(null);
      if (getSelectedProjectId() === request.projectId) selectProject(null);
    }
  }, [request, preparation.projects, selectedProjectId]);

  useEffect(() => {
    if (!request) return;
    const refresh = () => {
      const state = requestRef.current;
      if (!state) return;
      void readProjectPreparation(state.projectId, false).then((snapshot) => {
        if (!snapshot || !isCurrent(state)) return;
        const current = requestRef.current;
        if (current?.generation === state.generation) updateRequest({ ...current, readError: null });
        if (current?.activationRequestId && projectReturnClosed(snapshot, current.activationRequestId)) {
          updateRequest(null);
          if (getSelectedProjectId() === state.projectId) selectProject(null);
        }
      }).catch((error: unknown) => {
        if (!isCurrent(state)) return;
        const current = requestRef.current;
        if (current?.generation === state.generation) updateRequest({ ...current, readError: error });
      });
    };
    const visible = () => { if (document.visibilityState === "visible") refresh(); };
    window.addEventListener("focus", refresh);
    document.addEventListener("visibilitychange", visible);
    return () => {
      window.removeEventListener("focus", refresh);
      document.removeEventListener("visibilitychange", visible);
    };
  }, [request?.generation, request?.projectId]);

  const snapshot = request ? preparation.projects[request.projectId] ?? null : null;
  const active = Boolean(request && selectedProjectId === request.projectId);
  const matchingSnapshot = active && request && snapshot && snapshot.requestId === request.activationRequestId
    && snapshot.projectSourcePath === request.sourcePath && snapshot.projectManagementPath === request.managementPath
    ? snapshot : null;
  const completed = Boolean(matchingSnapshot && request && projectReturnClosed(matchingSnapshot, request.activationRequestId));
  const outcome = projectReturnFailure(matchingSnapshot, request?.commandError ?? null, request?.readError ?? null);
  return {
    request: active ? request : null,
    snapshot: matchingSnapshot,
    closing: Boolean(active && !completed),
    failed: outcome.failed,
    errors: outcome.errors,
    completed,
    beginProjectReturn,
    retryProjectReturn,
    readProjectReturn,
  };
}
