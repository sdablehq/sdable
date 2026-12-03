import { useEffect, useRef } from "react";
import { isDesktopShellAvailable, prepareChangesDraftTransport } from "../../lib/desktop";
import type { AgentPermissionMode } from "../../types/session";

export function useGeneralDiscussionDraftTransport(
  projectId: string | undefined,
  adapter: string | undefined,
  permission: AgentPermissionMode | null,
  draftId: string | undefined,
) {
  const reservation = useRef<{ id: string; taken: boolean; release: () => void } | null>(null);
  const replenish = useRef<(() => void) | null>(null);
  useEffect(() => {
    if (!projectId || !adapter || !isDesktopShellAvailable()
      || (permission !== "requestApproval" && permission !== "approveForMe")) return;
    const prepare = () => {
      const id = crypto.randomUUID();
      const prepared = prepareChangesDraftTransport(projectId, adapter, id, permission, true).catch(() => null);
      reservation.current = {
        id,
        taken: false,
        release: () => {
          void prepared.then((session) => session
            ? prepareChangesDraftTransport(projectId, adapter, id, permission, false, { reservation: session })
            : null).catch(() => {});
        },
      };
    };
    replenish.current = prepare;
    prepare();
    return () => {
      replenish.current = null;
      reservation.current?.release();
      reservation.current = null;
    };
  }, [projectId, adapter, permission]);

  useEffect(() => {
    const current = reservation.current;
    if (current?.taken && current.id !== draftId) {
      current.release();
      reservation.current = null;
      replenish.current?.();
    }
  }, [draftId]);

  return () => {
    const current = reservation.current;
    if (!current || current.taken) return undefined;
    current.taken = true;
    return current.id;
  };
}
