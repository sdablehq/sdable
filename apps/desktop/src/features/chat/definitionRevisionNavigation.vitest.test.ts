import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { expect, test } from "vitest";
import { AgentInteractionView } from "./AgentInteraction";
import { DefinitionPlanContext } from "./DefinitionPlanContext";
import { DefinitionRevisionAnchor } from "./DefinitionPlanAnchor";
import type { AgentInteractionRequest } from "../../types/agentInteraction";
import type { InteractionReader } from "./useAgentInteractions";

test("Draft revision is navigated from chat and composer instead of repeating its body and decisions", () => {
  const request: AgentInteractionRequest = { requestId: "revision", sessionId: "s", turnId: "t", revision: 1, presentation: "modal", processed: false, payload: { kind: "definitionRevision", arguments: { proposalRevision: 2, proposalFingerprint: "p", submissionFingerprint: "f" } }, definitionProposal: { title: "Exact title", description: "Exact proposal body", actionable: true, unavailableReason: null } };
  const reader = { requests: [request], error: null } as InteractionReader;
  const context = { plans: [], revisions: [request], open: () => {}, openRevision: () => {}, status: () => null, ownsRevision: () => true, revisionAnchor: () => null };
  for (const surface of ["chat", "composer"] as const) {
    const surfaceReader = { ...reader, requests: [{ ...request, presentation: surface === "chat" ? "blocker" as const : "modal" as const }] };
    const html = renderToStaticMarkup(createElement(DefinitionPlanContext.Provider, { value: context }, createElement(AgentInteractionView, { reader: surfaceReader, locale: "zh-CN", surface, sessionId: "s" })));
    expect(html).not.toContain("Exact proposal body");
    expect(html).not.toContain("确认采纳");
  }
  const outsideReader = { ...reader, requests: [{ ...request, presentation: "blocker" as const }], draft: () => ({}), busy: () => false, failure: () => null } as InteractionReader;
  const outside = renderToStaticMarkup(createElement(DefinitionPlanContext.Provider, { value: { ...context, ownsRevision: () => false } }, createElement(AgentInteractionView, { reader: outsideReader, locale: "zh-CN", surface: "chat", sessionId: "s" })));
  expect(outside).toContain("Exact proposal body");
  const anchor = renderToStaticMarkup(createElement(DefinitionPlanContext.Provider, { value: context }, createElement(DefinitionRevisionAnchor, { request, locale: "zh-CN" })));
  expect(anchor).toContain('data-interaction-id="revision"');
  expect(anchor).toContain("方案修订 #2 · Exact title");
  expect(anchor).not.toContain("Exact proposal body");
});
