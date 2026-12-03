import { useEffect } from "react";
import { useStore } from "zustand";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import { currentChangeDetail, emptyChangeDetail } from "../../actions/changeDetailReads";
import { changeDetailReads as details } from "../../actions/sharedChangeDetailReads";
import { ordinaryProjectionReadsPaused, subscribeReadAdmission } from "../../actions/readAdmission";
import { useProjectScope } from "../../state/project/useProjectStore";

export function useChangeProjection(projectId: string | null, changeId: string | null, revision: number | null, observation: number, visible = true) {
  const scope = useProjectScope(projectId);
  const state = useStore(scope.store, current => changeId ? current.details[changeId] ?? emptyChangeDetail : emptyChangeDetail);
  useEffect(() => visible && projectId && changeId ? details.retain(scope, changeId) : undefined, [scope, projectId, changeId, visible]);
  useEffect(() => {
    if (!visible || !projectId || !changeId) return;
    const read = () => { if (!ordinaryProjectionReadsPaused()) void details.read(scope, changeId, revision, observation); };
    read();
    return subscribeReadAdmission(read);
  }, [scope, projectId, changeId, revision, observation, visible]);
  const detail = state.value;
  const currentDetail = currentChangeDetail(state, revision);
  const error: ApplicationCommandError | null = state.error ? toAppResponseError(state.error, "Change details could not be read") : null;
  return { detail, currentDetail, error, unsupportedContentFormat: state.unsupportedContentFormat, retry: () => {
    if (projectId && changeId) void details.read(scope, changeId, revision, observation, true);
  } };
}
