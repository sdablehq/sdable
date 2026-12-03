import type { Translation } from "../../i18n/locales";

export function changeDeletionCopy(t: Translation, remove: boolean) {
  return {
    deleteChangeTitle: remove ? t.removeChangeTitle : t.deleteChangeTitle,
    deleteChangeDescription: remove ? t.removeChangeDescription : t.deleteChangeDescription,
    confirmDeleteChange: remove ? t.confirmRemoveChange : t.confirmDeleteChange,
    deleting: remove ? t.removingChange : t.deleting,
    deleteChangeInProgressDescription: remove ? t.removeChangeInProgressDescription : t.deleteChangeInProgressDescription,
    deleteChangeCompleteTitle: remove ? t.removeChangeCompleteTitle : t.deleteChangeCompleteTitle,
    deleteChangeCompleteDescription: remove ? t.removeChangeCompleteDescription : t.deleteChangeCompleteDescription,
    deleteChangeFailedTitle: remove ? t.removeChangeFailedTitle : t.deleteChangeFailedTitle,
  };
}
