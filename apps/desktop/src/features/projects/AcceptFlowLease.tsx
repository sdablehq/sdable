import { useEffect } from "react";
import { useProjectScope } from "../../state/project/useProjectStore";

export function AcceptFlowLease({ projectId, changeId }: { projectId: string; changeId: string }) {
  const scope = useProjectScope(projectId);
  useEffect(() => scope.retainChangeDemand(changeId), [scope, changeId]);
  return null;
}
