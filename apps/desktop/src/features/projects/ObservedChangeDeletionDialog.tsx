import type { ComponentProps } from "react";
import { useChangeProjection } from "./useChangeProjection";
import { ChangeDeletionDialog } from "./ChangeDeletionDialog";

export function ObservedChangeDeletionDialog(props: Omit<ComponentProps<typeof ChangeDeletionDialog>, "progress">) {
  const { change, status } = props.state;
  const { detail } = useChangeProjection(change.projectId, status === "deleted" ? null : change.id, change.revision, 0);
  return <ChangeDeletionDialog {...props} progress={detail?.cleanupProgress} />;
}
