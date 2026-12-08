import { createContext, useContext } from "react";
import type { DefinitionPlan } from "./definitionPlanHistory";
import type { MessageAnchor } from "./interactionTimeline";
import type { AgentInteractionRequest } from "../../types/agentInteraction";

import type {
  InitiativePlanAnchorSummary,
  ProjectPlanAnchorSummary,
} from "../../types/session";

type OpenInitiativePlan = (initiativeId: string, member?: {
  planId: string;
  kind: NonNullable<ProjectPlanAnchorSummary["initiative"]>["kind"];
}) => void;

export type DefinitionPlanReader = {
  plans: DefinitionPlan[];
  projectAnchors?: ProjectPlanAnchorSummary[] | undefined;
  openProjectAnchor?: (plan: ProjectPlanAnchorSummary) => void;
  initiativeAnchors?: InitiativePlanAnchorSummary[] | undefined;
  openInitiativePlan?: OpenInitiativePlan;
  captureInitiativeRedirect?: (proposalEventId: string) => OpenInitiativePlan | undefined;
  open: (plan: DefinitionPlan | null) => void;
  status: (plan: DefinitionPlan) => string | null;
  revisions: AgentInteractionRequest[];
  revisionSources?: MessageAnchor[];
  openRevision: (request: AgentInteractionRequest) => void;
  revisionAnchor: (request: AgentInteractionRequest) => MessageAnchor | null;
  ownsRevision: (request: AgentInteractionRequest) => boolean;
};
export const DefinitionPlanContext = createContext<DefinitionPlanReader | null>(null);
export const useDefinitionPlans = () => useContext(DefinitionPlanContext);
