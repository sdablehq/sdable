import { createElement, type ReactNode } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it, vi } from "vitest";
import type { ActionExecution } from "../../types/action";
import type { AcceptExecution, AcceptProgress } from "../../types/change";
import type { AcceptObservation } from "../../types/acceptObservation";
import { changeRuntimeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { AcceptanceSummary } from "../projects/AcceptanceSummary";
import { locales } from "../../i18n/locales";
import { ActionExecutionDialog, ExecutionProgressDialog } from "./ActionExecutionDialog";

vi.mock("../../components/ui/ProgressDialog", () => ({ ProgressDialog: (props: { busy?: boolean; startedAtMs?: number; finishedAtMs?: number; children?: ReactNode }) => createElement("mock-dialog", { "data-busy": String(props.busy), "data-start": String(props.startedAtMs), "data-finish": String(props.finishedAtMs) }, props.children) }));

const action: ActionExecution = { id: "action", sourceCommandId: "request", projectId: "project", changeId: "change", domain: "acceptance", actor: { kind: "human" }, kind: "acceptChange", title: "Accept", presentation: "dialog", status: "active", startedAtMs: 1000, updatedAtMs: 5000, deadlineAtMs: 9000, resultSourceTurnId: null, steps: [], outputs: [], recoverable: true, revision: 1 };
const progress: AcceptProgress = { projectId: "project", changeId: "change", commandId: "receipt", revision: 1, failed: false, done: false, failure: null, steps: [] };
const owner: AcceptExecution = { executionId: "owner", projectId: "project", changeId: "change", commandId: "request", step: "cleanupWorktree", stopping: false, stopFailure: null };
const view = (a: ActionExecution | null, p = progress): AcceptObservation => ({ requestCommandId: "request", progress: p, actionExecution: a, observationRevision: 1, closingState: "notClosing", closingObservation: null });
const render = (a: ActionExecution | null, current: AcceptExecution | null, p = progress) => renderToStaticMarkup(createElement(ActionExecutionDialog, { inspection: { projectId: "project", changeId: "change", commandId: "receipt" }, executions: a ? [a] : [], locale: "zh-CN", onOpenDiagnostics: () => {}, acceptObservations: [view(a, p)], acceptRequestFor: () => "request", acceptExecutionFor: () => current }));

describe("acceptance dialog shell", () => {
  it("does not count an ownerless active action or receipt as live", () => {
    const html = render(action, null);
    expect(html).toContain('data-busy="false"');
    expect(html).toContain('data-start="undefined"');
    expect(html).toContain('data-finish="undefined"');
    expect(render(null, null)).toContain('data-busy="false"');
  });
  it("counts only a matching active owner as live", () => {
    const html = render(action, owner);
    expect(html).toContain('data-busy="true"');
    expect(html).toContain('data-start="1000"');
    expect(render(null, owner)).toContain('data-busy="true"');
    expect(render(action, { ...owner, projectId: "other" })).toContain('data-busy="false"');
  });
  it("retains real terminal times and leaves Done not busy", () => {
    const html = render({ ...action, status: "completed" }, null, { ...progress, done: true });
    expect(html).toContain('data-busy="false"');
    expect(html).toContain('data-start="1000"');
    expect(html).toContain('data-finish="5000"');
    expect(render(null, owner, { ...progress, done: true })).toContain('data-busy="false"');
  });
  it("keeps the matching owner during closed cleanup and stopping", () => {
    for (const state of ["closed", "awaitingDecision", "failed"] as const) {
      const renderState = (current: AcceptExecution | null) => renderToStaticMarkup(createElement(ActionExecutionDialog, { inspection: { projectId: "project", changeId: "change", commandId: "receipt" }, executions: [action], locale: "zh-CN", onOpenDiagnostics: () => {}, acceptObservations: [{ ...view(action), closingState: state }], acceptRequestFor: () => "request", acceptExecutionFor: () => current }));
      expect(renderState({ ...owner, stopping: true })).toContain('data-busy="true"');
      expect(renderState({ ...owner, stopping: true })).toContain("正在停止");
      expect(renderState(null)).toContain('data-busy="false"');
    }
  });
  it("shows the same recovery owner in the summary and dialog until Done", () => {
    const runtime = changeRuntimeFixture({ state: { stage: "ready", acceptance: { kind: "integrating", commandId: "request" } }, acceptExecution: owner, acceptProgress: progress });
    const summary = renderToStaticMarkup(createElement(AcceptanceSummary, { runtime, actions: [action], t: locales["zh-CN"], onViewDetails: () => {} }));
    expect(summary).toContain("acceptance-summary__status--running");
    expect(render(action, owner)).toContain('data-busy="true"');
    const done = renderToStaticMarkup(createElement(AcceptanceSummary, { runtime: { ...runtime, acceptProgress: { ...progress, done: true } }, actions: [action], t: locales["zh-CN"], onViewDetails: () => {} }));
    expect(done).toBe("");
  });
  it("keeps a stopping owner visible despite a failed receipt", () => {
    const failed = { ...progress, failed: true, failure: "退出未确认" };
    const html = render(action, { ...owner, stopping: true }, failed);
    expect(html).toContain('data-busy="true"');
    expect(html).toContain("正在停止");
  });
  it("does not report a persisted active action without a live owner as running", () => {
    for (const status of ["active", "needsInput"] as const) {
      const runtime = changeRuntimeFixture({ state: { stage: "ready", acceptance: { kind: "integrating", commandId: "request" } }, acceptExecution: null, acceptProgress: progress });
      const summary = renderToStaticMarkup(createElement(AcceptanceSummary, { runtime, actions: [{ ...action, status }], t: locales["zh-CN"], onViewDetails: () => {} }));
      expect(summary).toContain("acceptance-summary__status--incomplete");
      expect(summary).not.toContain("acceptance-summary__status--running");
    }
  });
  it("lets a completed recovery supersede an earlier failed receipt", () => {
    const failed = { ...action, id: "failed", sourceCommandId: "receipt", status: "failed" as const, updatedAtMs: 4000 };
    const recovered = { ...action, id: "recovery", sourceCommandId: "recovery", status: "completed" as const, updatedAtMs: 6000, resultSummary: { acceptCommandId: "receipt" } };
    const runtime = changeRuntimeFixture({ state: { stage: "ready", acceptance: { kind: "integrating", commandId: "receipt" } }, acceptExecution: null, acceptProgress: { ...progress, failed: true, failure: "旧失败" } });
    const summary = renderToStaticMarkup(createElement(AcceptanceSummary, { runtime, actions: [failed, recovered], t: locales["zh-CN"], onViewDetails: () => {} }));
    expect(summary).toContain("acceptance-summary__status--incomplete");
    expect(summary).not.toContain("acceptance-summary__status--failed");
  });
  it("offers explicit recovery for an interrupted exact request without an owner", () => {
    const interrupted = { ...action, status: "failed" as const, blocker: "actionExecution.interrupted", resultSummary: { acceptCommandId: "receipt" } };
    const html = renderToStaticMarkup(createElement(ActionExecutionDialog, { inspection: { projectId: "project", changeId: "change", commandId: "receipt" }, executions: [interrupted], locale: "zh-CN", onOpenDiagnostics: () => {}, acceptObservations: [{ ...view(interrupted), closingState: "closed" }], acceptRequestFor: () => "request", acceptExecutionFor: () => null, renderAcceptRecovery: () => "explicit recovery" }));
    expect(html).toContain("explicit recovery");
  });
  it("preserves ordinary action shell behavior", () => {
    const html = renderToStaticMarkup(createElement(ExecutionProgressDialog, { execution: { ...action, kind: "stopAll" }, locale: "zh-CN", onClose: () => {}, children: null }));
    expect(html).toContain('data-busy="undefined"');
    expect(html).toContain('data-start="1000"');
  });
});
