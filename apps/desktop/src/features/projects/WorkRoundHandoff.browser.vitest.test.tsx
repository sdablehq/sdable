import { expect, vi } from "vitest";
import { emit } from "@tauri-apps/api/event";
import { getProjectionSignal } from "../../actions/subscriptions";
import { userEvent } from "vitest/browser";
import { render } from "vitest-browser-react/pure";
import { ChangeActivityStatus } from "./ChangeActivityStatus";
import { test, t, workRound } from "./ProjectSessionRail.workRound.fixture.test";

test("Ready 摘要从已完成的审核回到原 worker，不触发派发或更改历史", async ({
  rail: { scroll, row, summary, selectedSessions, selectedChanges, commands, historyReads },
}) => {
  expect(row(scroll(), "Reviewer settled")).toBeUndefined();
  const button = summary(scroll(), "Settled change");
  expect(button.textContent).toBe(`${t.workRoundOutcomeReady} ${t.workRoundReviewApprovedNumber(1)}`);
  const start = commands.length;
  await userEvent.click(button);
  console.log("Ready", button.textContent, selectedSessions, "IPC after click", commands.slice(start));
  expect(selectedSessions).toEqual(["worker:settled"]);
  expect(selectedChanges).toEqual(["settled"]);
  expect(commands.slice(start).filter(command => command !== "read_session_realtime_snapshot")).toEqual([]);
  expect(historyReads).toEqual([]);
});

for (const outcome of ["stopped", "failed", "ready"] as const) {
  test(`保留审核者绑定时 ${outcome} 点击只选明确 worker，缺失时禁用`, async ({
    rail: { publishRotation, round14, summary, scroll, group, selectedSessions, commands, railReads },
  }) => {
    const before = railReads();
    const { workerSessionId, reviewSessionId, roundId, ordinal } = round14;
    const closed = workRound({
      working: false, playing: false,
      round: { roundId, ordinal, role: "closed", expectedOutcome: "formalReview", outcome },
      latestReview: { roundId, submissionOrdinal: 1, approved: outcome === "ready" ? true : null },
      latestSessionId: reviewSessionId, lastActiveSessionId: reviewSessionId,
      workerSessionId, boundSessionIds: [workerSessionId, reviewSessionId],
    });
    await publishRotation({ workRoundSummary: { summary: closed } });
    await vi.waitFor(() => expect(group(scroll(), "Reviewing change")).toBeDefined());
    const button = () => summary(scroll(), "Reviewing change");
    const start = commands.length;
    await userEvent.click(button());
    console.log(outcome, button().textContent, { selectedSessions, commands: commands.slice(start) });
    expect(selectedSessions).toEqual([workerSessionId]);
    expect(commands.slice(start).filter(command => command !== "read_session_realtime_snapshot")).toEqual([]);
    await publishRotation({ workRoundSummary: { summary: { ...closed, workerSessionId: null } } });
    await vi.waitFor(() => expect(button().disabled).toBe(true));
    button().click();
    expect(selectedSessions).toEqual([workerSessionId]);
    expect(railReads()).toBe(before);
  });
}

for (const outcome of ["incomplete", "superseded"] as const) {
  test(`首次送审前 ${outcome} 换人，B 绑定后点击仍进入 A，B 开工后才切换`, async ({
    rail: { projectId, pinned, scroll, group, summary, selectedSessions, selectedBlockers, railReads, publishRotation, activity },
  }) => {
    const before = railReads();
    const title = "Reviewing change";
    const publish = (facts: ReturnType<typeof workRound>) => publishRotation({ workRoundSummary: { summary: facts } });
    const click = async (running: boolean, session: string, label: string) => {
      const area = running ? pinned() : scroll();
      await vi.waitFor(() => expect(group(area, title)).toBeDefined());
      const button = summary(area, title);
      const index = selectedSessions.length;
      await userEvent.click(button);
      console.info(outcome, button.textContent, "selected", selectedSessions[index]);
      expect(selectedSessions.slice(index)).toEqual([session]);
      expect(button.getAttribute("aria-label")).toBe(`${label}, ${t.workRoundReviewNotSubmitted}`);
      expect(group(running ? scroll() : pinned(), title)).toBeUndefined();
      expect(railReads()).toBe(before);
    };
    const first = workRound({
      round: { roundId: "rA", ordinal: 1, role: "worker", expectedOutcome: "readyOrBlockerCommand", outcome: null },
      working: false, latestReview: null, lastActiveSessionId: null,
      workerSessionId: "A", latestSessionId: "A", boundSessionIds: ["A"],
    });
    await publish(first);
    await click(false, "A", t.workRoundStatusUnknown);
    await publishRotation(activity("rA", "A", true));
    await click(true, "A", t.workRoundActivityImplementing);
    if (outcome === "superseded") {
      await publish({ ...first, lastActiveSessionId: "A", awaitingHuman: true,
        pendingBlockers: { count: 1, firstId: "choice", firstTitle: "选择分支", workerSessionId: "A" } });
      await vi.waitFor(() => expect(summary(pinned(), title).title).toBe("选择分支"));
      await userEvent.click(summary(pinned(), title));
      expect(selectedBlockers).toEqual(["choice"]);
    }
    await publish({ ...first, lastActiveSessionId: "A", pendingBlockers: null,
      round: { ...first.round!, role: "closed", outcome } });
    await click(false, "A", outcome === "incomplete" ? t.workRoundOutcomeIncomplete : t.workRoundOutcomeSuperseded);
    const next = workRound({
      round: { ...first.round!, roundId: "rB", ordinal: 2 },
      working: false, latestReview: null, lastActiveSessionId: "A", pendingBlockers: null,
      workerSessionId: "B", latestSessionId: "B", boundSessionIds: ["A", "B"],
    });
    await publish(next);
    await vi.waitFor(() => expect(summary(scroll(), title).dataset.activity).not.toBe("settled"));
    await click(false, "A", t.workRoundActivityHandoff);
    await emit("sdable-projection-invalidated", {
      revision: getProjectionSignal().revision + 1, projectId, domain: "session", resourceId: "A",
    });
    await publishRotation(activity("rA", "A", true));
    await publishRotation(activity("rB", "A", true));
    await click(false, "A", t.workRoundActivityHandoff);
    await publishRotation(activity("rB", "B", true));
    await click(true, "B", t.workRoundActivityImplementing);
    await publishRotation(activity("rA", "A", false));
    await click(true, "B", t.workRoundActivityImplementing);
  });
}

test("未派发、首次受审、拒绝后换人、实际返工与第二次受审逐帧更新，交接只打开上个活动会话", async ({
  rail: { pinned, scroll, group, summary, selectedSessions, railReads, publishRotation, activity },
}) => {
  const title = "Reviewing change";
  const before = railReads();
  const bind = async (ordinal: number, role: "worker" | "reviewer" | "closed", lastActiveSessionId?: string) => {
    const reviewing = role !== "worker";
    const roundId = `r${ordinal}`;
    const n = reviewing ? ordinal : ordinal - 1;
    const worker = `w${ordinal}`;
    const reviewer = `v${ordinal}`;
    const bound = workRound({
      working: false,
      latestSessionId: reviewing ? reviewer : worker,
      boundSessionIds: [...(reviewing ? [reviewer] : []), worker, ...(ordinal > 1 ? ["v1", "w1"] : [])],
      round: { roundId, ordinal, role, expectedOutcome: reviewing ? "formalReview" : "readyOrBlockerCommand",
        outcome: role === "closed" ? "rejected" : null },
      latestReview: n ? { roundId: `r${n}`, submissionOrdinal: n, approved: role === "reviewer" ? null : false } : null,
    });
    await publishRotation({ workRoundSummary: { summary: { ...bound, lastActiveSessionId, workerSessionId: worker } } });
  };
  const check = async (running: boolean, left: string, right: string, target?: string) => {
    const area = running ? pinned() : scroll();
    await vi.waitFor(() => {
      expect(group(area, title)).toBeDefined();
      expect(summary(area, title).textContent).toBe(`${left} ${right}`);
      expect(summary(area, title).disabled).toBe(!target);
    });
    const button = summary(area, title);
    expect(group(running ? scroll() : pinned(), title)).toBeUndefined();
    expect(button.getAttribute("aria-label")).toBe(`${left}, ${right}`);
    expect(button.querySelectorAll(".chat-change-group__work-round-spinner")).toHaveLength(running ? 1 : 0);
    if (target) {
      const count = selectedSessions.length;
      await userEvent.click(button);
      expect(selectedSessions.slice(count)).toEqual([target]);
    }
    expect(railReads()).toBe(before);
  };
  const first = t.workRoundReviewNumber(1), failed = t.workRoundReviewRejectedNumber(1);
  const handoff = t.workRoundActivityHandoff, second = t.workRoundReviewNumber(2);
  await bind(1, "worker");
  await check(false, t.workRoundStatusUnknown, t.workRoundReviewNotSubmitted, "w1");
  await publishRotation(activity("r1", "w1", true));
  await check(true, t.workRoundActivityImplementing, t.workRoundReviewNotSubmitted, "w1");
  await bind(1, "reviewer", "w1");
  await check(false, handoff, first, "w1");
  await publishRotation(activity("r1", "v1", true));
  await check(true, t.workRoundActivityReviewing, first, "v1");
  await publishRotation(activity("r1", "v1", false));
  await check(false, handoff, first, "v1");
  await bind(1, "closed", "v1");
  await check(false, handoff, failed, "v1");
  await bind(2, "worker", "v1");
  await publishRotation(activity("r1", "w1", true));
  await check(false, handoff, failed, "v1");
  await publishRotation(activity("r2", "w1", true));
  await check(false, handoff, failed, "v1");
  await publishRotation(activity("r1", "v1", true));
  await check(false, handoff, failed, "v1");
  await publishRotation(activity("r2", "w2", true));
  await check(true, t.workRoundActivityRevising, failed, "w2");
  await bind(2, "reviewer", "w2");
  await check(false, handoff, second, "w2");
  await publishRotation(activity("r2", "v2", true));
  await check(true, t.workRoundActivityReviewing, second, "v2");
  await bind(2, "reviewer");
  await check(false, handoff, second);
});

test("执行者等待与开工或待答复重叠时，Active 和右栏保持同一优先级，清除后均静态", async ({
  rail: { pinned, scroll, summary, railReads, publishRotation, configuredExecutors, selectedBlockers },
}) => {
  const before = railReads();
  const pending = { count: 2, firstTitle: "选定发布分支", firstId: "pending1", workerSessionId: "worker:working" };
  const card = (facts: ReturnType<typeof workRound>) =>
    <ChangeActivityStatus workRound={facts} locale="zh-CN" t={t} onOpen={undefined} />;
  const { container, rerender } = await render(card(workRound()));
  for (const executorWait of ["waiting", "needsAction"] as const) {
    const wait = executorWait === "waiting" ? t.workRoundExecutorWaiting : t.workRoundExecutorNeedsAction;
    for (const [working, awaitingHuman] of [[false, false], [true, false], [true, true], [false, true]] as const) {
      const facts = workRound({ working, awaitingHuman, executorWait, pendingBlockers: awaitingHuman ? pending : null });
      await publishRotation({ workRoundSummary: { summary: facts } });
      await rerender(card(facts));
      const button = () => summary(pinned(), "Reviewing change");
      const blocker = t.workRoundBlockersPending(2);
      const label = awaitingHuman ? blocker : working ? t.workRoundActivityImplementing : wait;
      await vi.waitFor(() => expect(button().textContent).toContain(label));
      expect(button().textContent?.includes(wait)).toBe(!working && !awaitingHuman);
      expect(container!.textContent?.includes(wait)).toBe(!working && !awaitingHuman);
      expect(container!.textContent?.includes(pending.firstTitle)).toBe(awaitingHuman);
      expect(container!.textContent?.includes(awaitingHuman ? t.changeTaskStillRunning : t.changeTaskRunning)).toBe(working);
      expect(Boolean(container!.querySelector(".change-activity__mark"))).toBe(working);
      expect(button().hasAttribute("data-working")).toBe(working);
      await userEvent.click(button());
      if (working && !awaitingHuman) {
        const cleared = workRound({ working: true });
        await publishRotation({ workRoundSummary: { scope: {
          sessionId: cleared.latestSessionId!, roundId: cleared.round!.roundId,
        }, status: { playing: true, working: true, awaitingHuman: false, pendingBlockers: null } } });
        await rerender(card(cleared));
        expect(button().textContent).toBe(`${t.workRoundActivityImplementing} ${t.workRoundReviewNotSubmitted}`);
        expect(button().querySelector(".chat-change-group__work-round-spinner")).not.toBeNull();
        expect(container!.textContent).toBe(t.changeTaskRunning);
        expect(container!.querySelector(".change-activity__mark")).not.toBeNull();
      }
    }
  }
  expect(configuredExecutors).toHaveLength(2);
  expect(selectedBlockers).toEqual(Array(4).fill("pending1"));
  for (const playing of [true, false]) {
    const facts = workRound({ working: false, playing });
    await publishRotation({ workRoundSummary: { summary: facts } });
    await rerender(card(facts));
    const expected = playing ? t.workRoundStatusUnknown : t.workRoundPaused;
    await vi.waitFor(() => expect(summary(scroll(), "Reviewing change").textContent).toContain(expected));
    expect(container!.textContent).toBe(expected);
    expect(container!.querySelector(".change-activity__mark")).toBeNull();
  }
  expect(railReads()).toBe(before);
});

test("轮次绑定和后续会话通知不重读 Change 页，独立会话仍刷新", async ({
  rail: { railReads, projectId, pinned, summary },
}) => {
  const before = railReads();
  const notify = (resourceId: string) => emit("sdable-projection-invalidated", {
    revision: getProjectionSignal().revision + 1, projectId, domain: "session", resourceId,
  });
  await notify("worker:reviewing");
  await notify("reviewer:reviewing");
  await notify("worker:working");
  await vi.waitFor(() => expect(summary(pinned(), "Reviewing change").textContent).toContain(t.workRoundActivityReviewing));
  expect(railReads()).toBe(before);
  await notify("independent:working");
  await vi.waitFor(() => expect(railReads()).toBe(before + 1));
  expect(summary(pinned(), "Reviewing change").textContent).toContain(t.workRoundActivityReviewing);
});
