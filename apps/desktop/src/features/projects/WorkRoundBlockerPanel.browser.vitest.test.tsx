import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import type { RuntimeWorkRoundBlocker, WorkRoundBlockerDecision } from "../../lib/workRoundBlockers";
import { ChangeHumanDecisions as WorkRoundBlockerPanel } from "./ChangeHumanDecisions";
import { humanDecisionsFixture } from "../../../../../quality/fixtures/data/human-decisions";
import { ChangeRuntimePanel } from "./ChangeRuntimePanel";
import "./changeWorkspace.scss";
import "../../styles/app.scss";
import { ChangeDetailWorkspace, type ChangeDetailViewState } from "./ChangeDetailWorkspace";
import { changeFixture } from "../../../../../quality/fixtures/data/domain-data";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import { locales } from "../../i18n/locales";
import { workspaceStore } from "../../state/workspace/workspaceStore";

let container: HTMLDivElement | undefined;

afterEach(async () => {
  await cleanupReact();

  clearMocks();
});

test("a linked blocker presents the step and requested reply, and retains a saved answer", async () => {
  const first: RuntimeWorkRoundBlocker = {
    id: "blocker:1", changeId: "change", attemptId: "attempt", roundId: "round",
    originTurnId: "turn", revision: 0, decision: null, actionable: true, turnStartedAtMs: 2000,
    content: {
      title: "Choose a config format",
      explanation: "The startup loader needs the selected format.\n\nAn earlier trial used both formats.",
      humanAction: "Reply with TOML or JSON.",
    },
  };
  const second = { ...first, id: "blocker:2", content: { ...first.content, title: "Choose an export name" } };
  let items = [first, second];
  const decisions: WorkRoundBlockerDecision[] = [];
  mockIPC((command, payload) => {
    if (command === "get_change_human_decisions") return humanDecisionsFixture(items);
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({changeId: "change"});
    if (command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "decide_work_round_blocker") {
      const input = payload as { blockerId: string; decision: WorkRoundBlockerDecision };
      expect(input.blockerId).toBe(first.id);
      decisions.push(input.decision);
      if (decisions.length === 1) throw new Error("Could not save the response");
      const decided = { ...first, revision: 1, decision: input.decision, actionable: false };
      items = [decided, second];
      return decided;
    }
    throw new Error(`Unexpected Host IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<WorkRoundBlockerPanel projectId="project" changeId="change"
    locale="en-US" target={{ blockerId: first.id }} />, { container: container! });

  const selected = () => container!.querySelector<HTMLElement>('article[aria-label="Choose a config format"]')!;
  await vi.waitFor(() => expect(document.activeElement).toBe(selected()));
  const group = (name: string) => selected().querySelector<HTMLElement>(`[role="group"][aria-label="${name}"]`)!;
  const fontSize = (element: Element) => parseFloat(getComputedStyle(element).fontSize);
  const problem = () => group("Blocker explanation").querySelector("p")!;
  const action = () => group("Requested action");
  expect(problem().innerText).toBe("The startup loader needs the selected format.");
  expect(action().innerText).toBe("Reply with TOML or JSON.");
  expect(fontSize(selected().querySelector("h4")!)).toBeGreaterThan(fontSize(problem()));
  expect(selected().innerText).not.toContain("An earlier trial");
  const response = selected().querySelector("textarea")!;
  await userEvent.fill(response, "TOML");
  await vi.waitFor(() => expect(Object.values(workspaceStore.read("project").unsavedDrafts)).toContain(true));
  const submit = [...selected().querySelectorAll("button")].find(button => button.textContent === "Submit response")!;
  await userEvent.click(submit);
  const failure = () => selected().querySelector<HTMLElement>('[role="alert"]');
  await vi.waitFor(() => expect(failure()?.innerText).toContain("Action failed"));
  await userEvent.click(failure()!.querySelector("summary")!);
  expect(failure()?.innerText).toContain("Could not save the response");
  expect(response.value).toBe("TOML");
  await userEvent.click(submit);
  await vi.waitFor(() => expect(selected().innerText).toContain("Answered"));
  await vi.waitFor(() => expect(Object.values(workspaceStore.read("project").unsavedDrafts)).toEqual([]));
  expect(selected().innerText).not.toContain("An earlier trial");
  await userEvent.click(selected().querySelector("summary")!);
  expect(selected().innerText).toContain("An earlier trial used both formats.");
  expect(action().innerText).toBe("Reply with TOML or JSON.");
  expect(group("Saved response").innerText).toBe("TOML");
  expect(fontSize(selected().querySelector(".work-round-blocker__identity > span:first-child")!)).toBeGreaterThan(fontSize(problem()));
  expect(selected().querySelector("textarea")).toBeNull();
  expect(decisions).toEqual(Array.from({ length: 2 }, () => ({ kind: "handled", resolution: "TOML" })));
  expect(container.querySelector('article[aria-label="Choose an export name"] textarea')).not.toBeNull();
});


test("Runtime keeps five blockers in timestamp order across rounds and folds the last decision in place", async () => {
  const projectId = "runtime-round";
  const change = changeFixture({ id: "runtime-change", projectId, stage: "Running" });
  const scope = { changeId: change.id, attemptId: "attempt", roundId: "round" };
  const longTitle = "ExportFilenameWithoutSpaces".repeat(5);
  const pending: RuntimeWorkRoundBlocker = { ...scope, id: "pending", originTurnId: "turn", revision: 0, decision: null, actionable: true, turnStartedAtMs: 5000,
    content: { title: longTitle, explanation: "Naming the export needs a filename.", humanAction: "Reply with report.json or summary.json." } };
  const historical: RuntimeWorkRoundBlocker[] = [4000, 3000, 2000, 1000].map((turnStartedAtMs, index) => ({
    ...pending, id: `answered-${index}`, roundId: `old-round-${index}`, turnStartedAtMs,
    revision: 1, decision: { kind: "handled", resolution: `Saved answer ${index}` }, actionable: false,
    content: { ...pending.content, title: `${index}${longTitle}` },
  }));
  let items = [pending, ...historical];
  const reads: unknown[] = [];
  const decisions: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ sessionId: null, changeId: change.id });
    if (command === "get_change_interactions" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_change_human_decisions") {
      reads.push(args);
      return humanDecisionsFixture(items);
    }
    if (command === "decide_work_round_blocker") {
      decisions.push(args);
      const decided: RuntimeWorkRoundBlocker = { ...pending, revision: 1, decision: { kind: "ignored" }, actionable: false };
      items = [decided, ...historical];
      return decided;
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  container = document.body.appendChild(document.createElement("div"));
  container.style.width = "400px";

  await renderReact(<ChangeRuntimePanel active blockerTarget={{ blockerId: pending.id }} change={change} runtime={null} services={[]} workspacePath={null}
    revealingWorkspace={false} onOpenWorkspace={() => {}} t={locales["en-US"]} locale="en-US" />, { container: container! });

  const section = () => container!.querySelector<HTMLElement>(".change-runtime-attention:has(.work-round-blockers)");
  await vi.waitFor(() => expect(section()?.textContent).toContain(longTitle));
  expect(section()?.textContent).toContain("Reply with report.json or summary.json.");
  expect(section()?.getAttribute("data-enter-highlight")).toBe("true");
  await vi.waitFor(() => expect(document.activeElement).toBe(section()?.querySelector(".work-round-blocker")));
  expect(section()?.querySelectorAll(".work-round-blocker")).toHaveLength(5);
  expect(section()?.querySelectorAll(".work-round-blocker > details:not([open])")).toHaveLength(4);
  const firstHistory = section()!.querySelector(".work-round-blocker > details > summary")!;
  const heading = section()!.querySelector(".work-round-blocker__heading")!;
  const pendingTitle = heading.querySelector("h4")!;
  const historyTitle = firstHistory.querySelector<HTMLElement>(".work-round-blocker__identity > span:first-child")!;
  for (const [title, fullTitle] of [[pendingTitle, longTitle], [historyTitle, historical[0]!.content.title]] as const) {
    expect(title.textContent).toBe(fullTitle);
    expect(getComputedStyle(title).whiteSpace).toBe("nowrap");
    expect(getComputedStyle(title).textOverflow).toBe("ellipsis");
    expect(title.scrollWidth).toBeGreaterThan(title.clientWidth);
    expect(title.title).toBe(fullTitle);
  }
  expect(container.scrollWidth).toBe(container.clientWidth);
  for (const row of [heading, firstHistory]) {
    expect(row.querySelector("time")!.getBoundingClientRect().right).toBeLessThanOrEqual(row.getBoundingClientRect().right);
    expect(row.querySelector(".work-round-blocker__status")!.getBoundingClientRect().right).toBeLessThanOrEqual(row.getBoundingClientRect().right);
  }
  expect(Array.from(section()!.querySelectorAll("time"), time => Date.parse(time.dateTime))).toEqual([5000, 4000, 3000, 2000, 1000]);
  expect(reads).toEqual([{ projectId, changeId: change.id }]);
  const oldest = section()!.querySelector<HTMLElement>(".work-round-blocker:last-child")!;
  await userEvent.click(oldest.querySelector("summary")!);
  expect(oldest.innerText).toContain("Saved answer 3");
  await userEvent.click([...section()!.querySelectorAll("button")].find(button => button.textContent === "Ignore")!);
  await vi.waitFor(() => expect(section()?.querySelector(".work-round-blocker:first-child > details:not([open])")).toBeTruthy());
  expect(section()?.hasAttribute("data-enter-highlight")).toBe(false);
  expect(oldest.querySelector("details")?.open).toBe(true);
  const ignored = section()!.querySelector(".work-round-blocker:first-child")!;
  await userEvent.click(ignored.querySelector("summary")!);
  expect(ignored.querySelector('[aria-label="Saved response"]')).toBeNull();
  expect(decisions).toEqual([expect.objectContaining({ projectId, scope, blockerId: pending.id,
    expectedRevision: 0, decision: { kind: "ignored" } })]);
});

test("opening the Runtime tab lets Human answer blockers from a stopped round", async () => {
  const change = changeFixture({ id: "stopped-change", projectId: "stopped-project", stage: "Running" });
  const stopped: RuntimeWorkRoundBlocker = {
    changeId: change.id, attemptId: "attempt", roundId: "stopped", id: "pending", originTurnId: "turn",
    revision: 0, decision: null, actionable: true, turnStartedAtMs: 3000,
    content: { title: "Choose export format", explanation: "The exporter needs a format.", humanAction: "Choose CSV or JSON." },
  };
  const reads = vi.fn();
  let deferred: ((result: RuntimeWorkRoundBlocker[]) => void) | undefined;
  let delayRead = false;
  let items: RuntimeWorkRoundBlocker[] = [stopped, { ...stopped, id: "decided", actionable: false, turnStartedAtMs: 2000, decision: { kind: "ignored" } }];
  const decisions: unknown[] = [];
  mockIPC((command, args) => {
    if (command === "read_session_realtime_snapshot") return sessionRealtimeSnapshot({ changeId: change.id });
    if (command === "get_change_interactions" || command === "get_agent_permission_attention") return [];
    if (command === "get_projection_invalidation_revision") return 1;
    if (command === "get_change_human_decisions") {
      reads(args);
      expect(args).toEqual({ projectId: change.projectId, changeId: change.id });
      return delayRead ? new Promise<RuntimeWorkRoundBlocker[]>(resolve => { deferred = resolve; }).then(items => humanDecisionsFixture(items)) : humanDecisionsFixture(items);
    }
    if (command === "decide_work_round_blocker") {
      decisions.push(args);
      const decided = { ...items[0]!, revision: 1, actionable: false, decision: { kind: "ignored" } } as const;
      items = [decided, items[1]!];
      return decided;
    }
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  function Detail() {
    const [viewState, setViewState] = useState<ChangeDetailViewState>({ activeTab: "definition", scrollTop: 0 });
    return <ChangeDetailWorkspace changeId={change.id} stage={change.stage} viewState={viewState} onViewStateChange={setViewState}
      labels={{ stageBook: "Change", sections: "Tabs" }}
      tabLabels={{ definition: "Definition", requirements: "Requirements", runtime: "Runtime", history: "History" }}
      sections={[
        { id: "definition", label: "Definition", content: <p>Definition</p> },
        { id: "runtime", label: "Runtime", content: <ChangeRuntimePanel active={viewState.activeTab === "runtime"}
          change={change} services={[]} workspacePath={null} revealingWorkspace={false} onOpenWorkspace={() => {}}
          t={locales["en-US"]} locale="en-US" /> },
      ]} />;
  }
  container = document.body.appendChild(document.createElement("div"));

  await renderReact(<Detail />, { container: container! });
  expect(reads).not.toHaveBeenCalled();
  await userEvent.click(container.querySelector<HTMLButtonElement>('[role="tab"][aria-controls$="-runtime"]')!);
  const panel = () => container!.querySelector('.change-card-surface [role="tabpanel"]:not([hidden]) .change-runtime-attention:has(.work-round-blockers)');
  await vi.waitFor(() => expect(panel()?.textContent).toContain("Choose CSV or JSON."));
  expect(panel()?.textContent).toContain("Awaiting your response");
  expect(panel()?.textContent).not.toContain("Stopped");
  expect(panel()?.querySelectorAll(".work-round-blocker > details:not([open])")).toHaveLength(1);
  const definitionTab = container.querySelector<HTMLButtonElement>('[role="tab"][aria-controls$="-definition"]')!;
  const runtimeTab = container.querySelector<HTMLButtonElement>('[role="tab"][aria-controls$="-runtime"]')!;
  await userEvent.click(definitionTab);
  delayRead = true;
  const handledElsewhere = { ...stopped, revision: 1, actionable: false, decision: { kind: "ignored" } } as const;
  const frame = () => container!.querySelector('.change-card-surface [role="tabpanel"]:not([hidden]) .change-runtime-attention');
  const mutations: MutationRecord[] = [];
  const observer = new MutationObserver(records => mutations.push(...records));
  const sharedFrame = container.querySelector(".change-runtime-attention")!;
  observer.observe(sharedFrame, { attributes: true, attributeOldValue: true, attributeFilter: ["hidden", "data-enter-highlight"] });
  try {
    await userEvent.click(runtimeTab);
    await vi.waitFor(() => expect(deferred).toBeTypeOf("function"));
    expect([...mutations, ...observer.takeRecords()]).toHaveLength(0);
  } finally {
    observer.disconnect();
  }
  expect(frame()?.hasAttribute("hidden")).toBe(true);
  expect(frame()?.hasAttribute("data-enter-highlight")).toBe(false);
  delayRead = false;
  items = [handledElsewhere, items[1]!];
  deferred!(items);
  await vi.waitFor(() => expect(panel()?.querySelectorAll(".work-round-blocker > details:not([open])")).toHaveLength(2));
  expect(panel()?.hasAttribute("data-enter-highlight")).toBe(false);
  items = [{ ...stopped, id: "new-pending" }, items[1]!];
  await userEvent.click(definitionTab);
  await userEvent.click(runtimeTab);
  await vi.waitFor(() => expect(panel()?.textContent).toContain("Awaiting your response"));
  expect(panel()?.getAttribute("data-enter-highlight")).toBe("true");
  const heading = panel()!.querySelector(".work-round-blocker__heading")!;
  expect(heading.querySelector(".work-round-blocker__heading-title > h4 + time")).toBeTruthy();
  expect(heading.querySelector(".work-round-blocker__status")).toBeTruthy();
  await userEvent.click([...panel()!.querySelectorAll("button")].find(button => button.textContent === "Ignore")!);
  await vi.waitFor(() => expect(panel()?.querySelectorAll(".work-round-blocker > details:not([open])")).toHaveLength(2));
  expect(panel()?.hasAttribute("data-enter-highlight")).toBe(false);
  expect(decisions).toEqual([expect.objectContaining({
    blockerId: "new-pending", scope: { changeId: change.id, attemptId: stopped.attemptId, roundId: stopped.roundId },
    decision: { kind: "ignored" },
  })]);
});
