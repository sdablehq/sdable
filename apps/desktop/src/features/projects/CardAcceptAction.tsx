import { AcceptButton } from "./AcceptButton";
import type { Translation } from "../../i18n/locales";
import type { BoardChange } from "../../types/change";
import type { CardActionRun } from "./useCardPreparation";
import { useAcceptInteraction } from "./AcceptInteraction";

export function CardAcceptAction({ change, t, pending, prepare, recovering = false }: {
  change: BoardChange; t: Translation; pending: boolean; recovering?: boolean;
  prepare: (change: BoardChange, run: CardActionRun) => void;
}) {
  const owner = useAcceptInteraction();
  return <AcceptButton t={t} label={recovering ? t.recoverAccept : t.acceptChange}
    executing={owner.isExecuting(change)} checking={pending} disabled={pending}
    onClick={() => prepare(change, (target, stillNeeded, feedback) => owner.acceptFromCard(target, stillNeeded, feedback))} />;
}
