import { mockIPC } from "@tauri-apps/api/mocks";
import { ipcArguments, numberArgument, stringArgument } from "../../../../fixtures/tauri/browser-ipc";
import type { ReviewFixtureState } from "./state";
declare const window: Window & typeof globalThis & ReviewFixtureState;

export function installReviewCommands() {
  mockIPC(async (command, payload) => {
    const args = ipcArguments(payload);
    if (command === "get_change_review") {
      if (window.pauseReviewRead) await new Promise<void>((_resolve, reject) => { window.failReviewRead = reject; });
      return window.savedDraft;
    }
    if (command === "save_change_review") {
      window.saveCalls++;
      if (window.failSave) throw Error("保存失败");
      const expectedDraftVersion = numberArgument(args, "expectedDraftVersion");
      return (window.savedDraft = {
        candidateBasis: stringArgument(args, "candidateBasis"),
        revision: window.savedDraft?.revision ?? 7,
        draftVersion: expectedDraftVersion + 1,
        comments: args.comments as ReviewFixtureState["comments"],
      });
    }
    throw Error("Unexpected review fixture command: " + command);
  }, { shouldMockEvents: true });
}
