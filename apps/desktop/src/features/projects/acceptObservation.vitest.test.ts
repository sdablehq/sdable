import { describe, expect, it } from "vitest";
import type { AcceptObservation } from "../../types/acceptObservation";
import { acceptObservationKey, acceptObservationNeedsRead, mergeAcceptObservation, selectAcceptObservation } from "./acceptObservation";

const view = (requestCommandId: string, observationRevision: number): AcceptObservation => ({
  requestCommandId, observationRevision, actionExecution: null, closingState: "notClosing", closingObservation: null,
  progress: { projectId: "project", changeId: "change", commandId: "receipt", revision: 4, done: false, failed: false, failure: null, steps: [] },
});

describe("same-source Accept observation", () => {
  it("keeps observing despite retained closing material and stops only at overall terminal facts", () => {
    const observing: AcceptObservation = { ...view("request", 1), closingState: "observing", progress: { ...view("request", 1).progress, closing: { remaining: [], observedAtMs: 1000 } } };
    expect(acceptObservationNeedsRead(observing)).toBe(true);
    expect(acceptObservationNeedsRead({ ...observing, progress: { ...observing.progress, done: true } })).toBe(false);
    expect(acceptObservationNeedsRead({ ...observing, progress: { ...observing.progress, failed: true } })).toBe(false);
    expect(acceptObservationNeedsRead({ ...observing, closingState: "closed" })).toBe(true);
    for (const closingState of ["awaitingDecision", "failed"] as const) expect(acceptObservationNeedsRead({ ...observing, closingState })).toBe(false);
  });
  it("replaces the complete exact-request pair and rejects late older observations", () => {
    const original = view("request", 9);
    const state = mergeAcceptObservation({}, original);
    expect(mergeAcceptObservation(state, { ...view("request", 8), progress: { ...original.progress, done: true } })).toBe(state);
    const next = { ...view("request", 10), progress: { ...original.progress, done: true } };
    expect(mergeAcceptObservation(state, next)[acceptObservationKey(next)]).toBe(next);
  });
  it("retains recovery requests independently and selects only captured scope and request", () => {
    const original = view("receipt", 100); const recovery = view("recovery", 2);
    const state = mergeAcceptObservation(mergeAcceptObservation({}, original), recovery);
    expect(selectAcceptObservation(Object.values(state), "project", "change", "recovery")).toBe(recovery);
    expect(selectAcceptObservation(Object.values(state), "project", "change", "receipt")).toBe(original);
    expect(selectAcceptObservation(Object.values(state), "other", "change", "recovery")).toBeUndefined();
  });
});
