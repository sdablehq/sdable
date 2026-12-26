import type { SessionSpace } from "../../types/session";
import type { AgentTrigger } from "../../types/agentIntent";

export function newSessionTriggerForSpace(space: SessionSpace, changeBound = false): Extract<AgentTrigger, `${string}NewSession`> {
  switch (space) {
    case "changes": return changeBound ? "changeNewSession" : "changesNewSession";
    case "specs": return "specsNewSession";
    case "principles": return "principlesNewSession";
    case "guide": return "guideNewSession";
    case "settings": return "settingsNewSession";
    default: {
      const unregisteredSpace: never = space;
      throw new Error(`New Session trigger is not registered for ${unregisteredSpace}`);
    }
  }
}
