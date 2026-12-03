import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";
import { locales } from "../../i18n/locales";
import { actionExecutionFixture } from "../../../../../quality/fixtures/data/domain-data";
import type { ActionExecution } from "../../types/action";
import type { AcceptExecution, AcceptProgress } from "../../types/change";
import type { AcceptObservation } from "../../types/acceptObservation";
import { AcceptanceProgressContent } from "./AcceptanceProgressContent";

const progress: AcceptProgress = { projectId: "project", changeId: "change", commandId: "receipt", revision: 1, failed: false, done: false, failure: null,
  steps: [{ step: "cleanupWorktree", state: "active", receiptId: null, result: "本轮删除 4 项，观察时间 10:00", error: null }] };
const execution: AcceptExecution = { executionId: "execution", projectId: "project", changeId: "change", commandId: "resume", step: "cleanupWorktree", stopping: false, stopFailure: null };
const observation: AcceptObservation = { requestCommandId: "resume", progress, actionExecution: null, observationRevision: 1, closingState: "notClosing", closingObservation: null };
const render = (owner: AcceptExecution | null, receipt: AcceptProgress, view?: AcceptObservation) => renderToStaticMarkup(createElement(AcceptanceProgressContent, { execution: owner, progress: receipt, t: locales["zh-CN"], observation: view }));

describe("acceptance receipt and owner association", () => {
  it("shows an active recovery for the original receipt via the current request observation", () => {
    const html = render(execution, progress, observation);
    expect(html).toContain('data-status="running"');
    expect(html).not.toContain("历史观察时间");
    expect(html).not.toContain("历史观察");
  });
  it("retains an ownerless sample as history and rejects unrelated observations", () => {
    expect(render(null, progress, observation)).toContain("历史观察");
    expect(render(execution, progress, { ...observation, progress: { ...progress, changeId: "other" } })).toContain("历史观察");
    expect(render(execution, progress)).toContain("历史观察");
    expect(render({ ...execution, projectId: "other" }, progress, observation)).toContain("历史观察");
    expect(render(execution, progress, { ...observation, progress: { ...progress, commandId: "other" } })).toContain("历史观察");
    expect(render({ ...execution, commandId: "receipt" }, progress)).toContain('data-status="running"');
  });
  it("keeps Done as completed without an active owner", () => {
    const done: AcceptProgress = { ...progress, done: true, steps: [{ ...progress.steps[0]!, state: "completed" }] };
    const html = render(null, done);
    expect(html).toContain(locales["zh-CN"].acceptCompleted);
    expect(html).not.toContain('data-status="running"');
    const withOwner = render(execution, done, { ...observation, progress: done });
    expect(withOwner).toContain(locales["zh-CN"].acceptCompleted);
    expect(withOwner).not.toContain('data-status="running"');
  });
  it("shows awaiting session close as a waiting state while real failures stay errors", () => {
    const base: Pick<ActionExecution, "id" | "projectId" | "changeId" | "kind" | "sourceCommandId" | "steps"> = {
      id: "action", projectId: "project", changeId: "change", kind: "acceptChange", sourceCommandId: "resume",
      steps: [{ key: "stopChangeSessions", status: "active", detail: "Normal close observation ended with remaining connection responsibilities" }],
    };
    const pending = actionExecutionFixture({ ...base, status: "needsInput", resultReason: "accept.closePending", blocker: "Claude Code: ProtocolNotification remains unconfirmed" });
    const waiting = renderToStaticMarkup(createElement(AcceptanceProgressContent, { execution, progress, t: locales["zh-CN"], observation, actionExecution: pending }));
    expect(waiting).toContain(locales["zh-CN"].acceptClosePending);
    expect(waiting).not.toContain("accept.closePending");
    expect(waiting).not.toContain('role="alert"');

    const failed = actionExecutionFixture({ ...base, status: "failed", resultReason: "ACP close failed", steps: [{ key: "stopChangeSessions", status: "failed", detail: "ACP close failed" }] });
    const failure = renderToStaticMarkup(createElement(AcceptanceProgressContent, { execution, progress, t: locales["zh-CN"], observation, actionExecution: failed }));
    expect(failure).toContain('role="alert"');
    expect(failure).not.toContain(locales["zh-CN"].acceptClosePending);
  });
  it("projects the original acceptance authorization without inferring historical sources", () => {
    expect(render(null, progress)).toContain("验收授权来源：历史未知");
    expect(render(null, { ...progress, presentedBasis: {executionSource: {kind: "human"}} })).toContain("Human 明确验收");
    const delegated: AcceptProgress = {...progress, presentedBasis: {executionSource: {kind:"delegated", authorizationId:"original-grant",policy:"change-orchestration-v1",grantedAtMs:123,taskId:"original-task",operationId:"original-accept"}}};
    const original = render(null, delegated);
    expect(original).toContain("Human 委托执行");
    expect(original).toContain("original-grant");
    const recovered = render(execution, delegated, {...observation,progress:delegated});
    expect(recovered).toContain("original-grant");
    expect(recovered).toContain("original-accept");
  });

});

it("retains a completed integration when later Git material changes", () => {
  const receipt: AcceptProgress = {
    ...progress, failed: true, failure: "worktree moved",
    steps: [
      { step: "fastForwardDestination", state: "completed", receiptId: null, result: "abc", error: null },
      { step: "cleanupWorktree", state: "failed", receiptId: null, result: null, error: "worktree moved",
        diagnostic: { kind: "gitMaterialChanged", detail: "worktree moved" } },
    ],
  };
  const html = render(null, receipt);
  expect(html).toContain("目标分支已写入");
  expect(html).toContain("Git 材料已变化");
  expect(html).not.toContain('role="alert"');
});

it("localizes an English closing observation and preserves its original explanation", () => {
  const remaining = {
    sessionId: "session", instanceId: "instance", observationId: "original",
    phase: "recordCommit" as const, reason: "原会话关闭结果尚未保存",
  };
  const html = renderToStaticMarkup(createElement(AcceptanceProgressContent, {
    execution, progress, locale: "en-US", t: locales["en-US"],
    observation: { ...observation, closingState: "awaitingDecision",
      closingObservation: { observedAtMs: 1, remaining: [remaining] } },
  }));
  expect(html).toContain("Waiting for the session closure record to be saved");
  expect(html).toMatch(/<details[\s\S]*Original explanation[\s\S]*原会话关闭结果尚未保存[\s\S]*<\/details>/u);
});
