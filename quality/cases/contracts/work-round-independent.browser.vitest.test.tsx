import { beforeEach, expect, test } from "vitest";
import { page, userEvent } from "vitest/browser";
import { mockIPC } from "@tauri-apps/api/mocks";
import { useState } from "react";
import { render as renderReact } from "vitest-browser-react/pure";
import { locales } from "../../../apps/desktop/src/i18n/locales";
import type { AgentSession } from "../../../apps/desktop/src/types/session";
import { changeQueries } from "../../../apps/desktop/src/state/project/changeQueries";
import { createWorkspaceStore } from "../../../apps/desktop/src/state/workspace/workspaceStore";
import { WorkspaceStoreContext } from "../../../apps/desktop/src/state/workspace/useWorkspaceStore";
import { ProjectSessionRail } from "../../../apps/desktop/src/features/projects/ProjectSessionRail";
import { ProjectChatWorkspace } from "../../../apps/desktop/src/features/projects/ProjectChatWorkspace";
import "../../../apps/desktop/src/styles/app.scss";

type Frame = { railRaw: string; navigationRaw: string | null; historyRaw: string; projectPageRaw: string; realtimeRaw: string | null };
type Capture = { projectId: string; changeId: string; changeTitle: string; ordinary: AgentSession; before: Frame; after: Frame; boundaries: object };
const original = import.meta.env.VITE_INDEPENDENT_SNAPSHOT as string | undefined;
const t = locales["zh-CN"];
const noop = () => {};

let container: HTMLDivElement | undefined;
let projectId: string | undefined;
beforeEach(() => () => {
  if (projectId) changeQueries.releaseProject(projectId);
});

test.skipIf(!original)("同次独立活动Turn与真实主暂停并存：Rail保持主摘要、普通聊天无节点或历史读取", async () => {
  await page.viewport(1280, 720);
  const capture = JSON.parse(original!) as Capture;
  projectId = capture.projectId;
  let phase: "before" | "after" = "before";
  const reads: Array<{ phase: string; command: string; args: unknown; originalResponse: string }> = [];
  const selected: string[] = [];
  const commands: string[] = [];
  mockIPC((command, args) => {
    commands.push(command);
    const frame = capture[phase];
    let raw: string;
    switch (command) {
      case "get_session_rail_changes": raw = frame.railRaw; break;
      case "get_project_session_page": raw = frame.projectPageRaw; break;
      case "get_session_navigation_projection":
        expect((args as { sessionId: string }).sessionId).toBe(capture.ordinary.id);
        raw = frame.navigationRaw!; break;
      case "read_session_realtime_snapshot": raw = frame.realtimeRaw!; break;
      case "get_work_round_projection": throw new Error("Ordinary Session must not request WorkRound history");
      default: throw new Error(`Unexpected independent snapshot command ${command}`);
    }
    reads.push({ phase, command, args, originalResponse: raw });
    return JSON.parse(raw) as unknown;
  }, { shouldMockEvents: true });
  const workspace = createWorkspaceStore(); workspace.selectProject(projectId);
  function Harness() {
    const [session, select] = useState<AgentSession | null>(null);
    return <WorkspaceStoreContext.Provider value={workspace}>
      <ProjectSessionRail projectId={capture.projectId} activeSpace="changes" behaviorSpace={null}
        sessions={[]} initializedSessions={[]} behaviorSessions={[]} selectedChangeId={capture.changeId}
        connectedSessionId={session?.id ?? null} changeOrder={[]} sessionOrder={{}} collapsedChanges={{}} expandedChanges={{}} t={t}
        intentReady={() => true} agentConfigurationRequired={false} onConfigureAgent={noop}
        openPendingOverallSession={noop} openPendingBehaviorSession={noop} openNewSession={noop} selectBehaviorSession={noop} selectOverallSession={noop}
        selectProjectSession={noop} selectRailChange={noop}
        selectRailSession={(_change, id) => { selected.push(id); expect(id).toBe(capture.ordinary.id); select(capture.ordinary); }}
        toggleCollapsed={noop} toggleExpanded={noop} startChangeDrag={noop} startSessionDrag={noop} enterChangeDrag={noop} enterSessionDrag={noop}
        dropChange={noop} dropSession={noop} endDrag={noop} startNewSessionPointer={noop} moveNewSessionPointer={noop} finishNewSessionPointer={noop} cancelNewSessionPointer={noop} />
      <main className="independent-chat">{session && <ProjectChatWorkspace projectId={capture.projectId} active chatSurface={{ kind: "established", sessionId: session.id }} selectedSession={session}
        changes={[{ id: capture.changeId, title: capture.changeTitle }]} t={t} locale="zh-CN" sending={false} archivingSessionId={null}
        content={<textarea aria-label="Independent message" />} onBack={noop} onOpenDiscussion={noop} onOpenDetail={noop} onArchive={noop} />}</main>
    </WorkspaceStoreContext.Provider>;
  }
  container = document.body.appendChild(document.createElement("div"));
  container.className = "board-shell";
  container.style.cssText = "display:grid;grid-template-columns:260px 1fr;width:1000px;height:650px";

  const render = async () => await renderReact(<Harness key={phase} />, { container: container! });
  const group = () => [...container!.querySelectorAll<HTMLElement>(".chat-change-group")].find(element => element.querySelector(".chat-change-group__title-text")?.textContent === capture.changeTitle);
  const summary = () => group()?.querySelector<HTMLButtonElement>(".chat-change-group__work-round");
  await render();
  await expect.poll(() => summary()?.textContent).toBeTruthy();
  const beforeText = summary()!.textContent;
  const beforeName = summary()!.getAttribute("aria-label");
  const beforeRows = group()!.querySelectorAll("button.global-work-item").length;
  phase = "after"; await render();
  await expect.poll(() => group()?.querySelectorAll("button.global-work-item").length).toBe(1);
  expect(summary()!.textContent).toBe(beforeText);
  expect(summary()!.getAttribute("aria-label")).toBe(beforeName);
  const row = group()!.querySelector<HTMLButtonElement>("button.global-work-item")!;
  expect(row.querySelector(".global-work-item__running")?.getAttribute("aria-label")).toBe(t.sessionRunning);
  const rowOriginal = row.outerHTML;
  await userEvent.click(row);
  await expect.poll(() => reads.some(read => read.command === "get_session_navigation_projection")).toBe(true);
  await expect.poll(() => container!.querySelector("textarea[aria-label='Independent message']")).not.toBeNull();
  expect(selected).toEqual([capture.ordinary.id]);
  expect(JSON.parse(capture.after.navigationRaw!).workRound).toBeNull();
  expect(container.querySelector(".independent-chat .work-round-progress")).toBeNull();
  expect(container.querySelector(".independent-chat .work-round-history-diagnostic")).toBeNull();
  expect(container.querySelector(".independent-chat .chat-workspace__conversation--with-work-round")).toBeNull();
  expect(commands.filter(command => command === "get_work_round_projection")).toEqual([]);
  expect(summary()!.textContent).toBe(beforeText);
  console.info(JSON.stringify({ observation: "independentReactSnapshotReplay", value: {
    boundaries: capture.boundaries, beforeText, afterText: summary()!.textContent, beforeName, afterName: summary()!.getAttribute("aria-label"), beforeRows,
    independentRowOriginal: rowOriginal, selected, ordinaryWorkRound: JSON.parse(capture.after.navigationRaw!).workRound,
    nodes: container.querySelectorAll(".independent-chat .work-round-node").length,
    historyReads: commands.filter(command => command === "get_work_round_projection").length, commands, reads,
  } }));
});
