import { useEffect } from "react";
import { useAcceptInteraction } from "./AcceptInteraction";

export function AcceptScopeBoundary({ scope }: { scope: string }) {
  const owner = useAcceptInteraction();
  useEffect(() => () => owner.withdrawUnsubmitted(), [owner, scope]);
  return null;
}
