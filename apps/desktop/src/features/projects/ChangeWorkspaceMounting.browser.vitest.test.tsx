import { afterEach, expect, test, vi } from "vitest";
import { cleanup, render as renderComponent } from "vitest-browser-react/pure";
import { useEffect, useState } from "react";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { ChangeWorkspaceSurface } from "./ChangeWorkspaceSurface";
import { ChangeDetailWorkspace } from "./ChangeDetailWorkspace";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { AssistantThread } from "../chat/AssistantThread";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import type { ChangeDetailTabId } from "./changeDetailPresentation";
import "../../styles/app.scss";

let container: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanup();
  vi.useRealTimers();
  container = undefined;
  clearMocks();
});

const until = (check: () => void) => vi.waitFor(check);

function Probe({ name, events }: { name: string; events: string[] }) {
  const [count, setCount] = useState(0);
  useEffect(() => {
    events.push(`mount:${name}`);
    return () => { events.push(`cleanup:${name}`); };
  }, [name, events]);
  return <button type="button" data-probe={name} onClick={() => setCount(value => value + 1)}>{name}:{count}</button>;
}

type WorkspaceView = "detail" | "chat" | "preview";

function SurfaceHarness({ events }: { events: string[] }) {
  const [view, setView] = useState<WorkspaceView>("detail");
  return <>
    {(["detail", "chat", "preview"] as const).map(id => <button type="button" id={`go-${id}`} key={id} onClick={() => setView(id)}>{id}</button>)}
    <ChangeWorkspaceSurface view={view} header={<h2>Change</h2>} stages={<span data-stages>stages</span>}
      detail={<>
        <Probe name="detail" events={events} />
        <div data-scroll style={{ height: 30, overflow: "auto" }}><div style={{ height: 200 }}>reading position</div></div>
        <details data-disclosure><summary>expanded reading</summary><p>body</p></details>
      </>}
      discussion={<Probe name="chat" events={events} />}
      preview={<Probe name="preview" events={events} />} />
  </>;
}

function viewOf(probe: Element | null) {
  return probe?.closest<HTMLElement>(".change-workspaces__view") ?? null;
}

test("first entry mounts only the current workspace; hiding stops effects but keeps state", async () => {
  const events: string[] = [];
  container = document.body.appendChild(document.createElement("div"));
  await renderComponent(<SurfaceHarness events={events} />, { container });

  expect(container.querySelector('[data-probe="detail"]')).not.toBeNull();
  expect(container.querySelector('[data-probe="chat"]')).toBeNull();
  expect(container.querySelector('[data-probe="preview"]')).toBeNull();
  expect(events).toEqual(["mount:detail"]);

  container.querySelector<HTMLButtonElement>('[data-probe="detail"]')!.click();
  await until(() => expect(container!.querySelector('[data-probe="detail"]')!.textContent).toBe("detail:1"));
  const scroller = container.querySelector<HTMLElement>("[data-scroll]")!;
  scroller.scrollTop = 40;
  const disclosure = container.querySelector<HTMLDetailsElement>("[data-disclosure]")!;
  disclosure.open = true;

  container.querySelector<HTMLButtonElement>("#go-chat")!.click();
  await until(() => expect(container!.querySelector('[data-probe="chat"]')).not.toBeNull());
  expect(container.querySelector('[data-probe="detail"]')).not.toBeNull();
  expect(viewOf(container.querySelector('[data-probe="detail"]'))!.hidden).toBe(true);
  await until(() => expect(events.filter(event => event === "cleanup:detail")).toHaveLength(1));
  expect(events).toContain("mount:chat");
  expect(container.querySelector('[data-probe="preview"]')).toBeNull();

  container.querySelector<HTMLButtonElement>("#go-detail")!.click();
  await until(() => expect(container!.querySelector('[data-probe="detail"]')!.textContent).toBe("detail:1"));
  expect(viewOf(container.querySelector('[data-probe="detail"]'))!.hidden).toBe(false);
  expect(container.querySelector<HTMLElement>("[data-scroll]")!.scrollTop).toBe(40);
  expect(container.querySelector<HTMLDetailsElement>("[data-disclosure]")!.open).toBe(true);
  await until(() => expect(events.filter(event => event === "cleanup:chat")).toHaveLength(1));
  expect(events.filter(event => event === "mount:detail")).toHaveLength(2);

  container.querySelector<HTMLButtonElement>("#go-preview")!.click();
  await until(() => expect(container!.querySelector('[data-probe="preview"]')).not.toBeNull());
  expect(events).toContain("mount:preview");
  container.querySelector<HTMLButtonElement>("#go-detail")!.click();
  await until(() => expect(viewOf(container!.querySelector('[data-probe="preview"]'))!.hidden).toBe(true));
  expect(container.querySelector('[data-probe="preview"]')).not.toBeNull();
  expect(events).not.toContain("cleanup:preview");
});

function DetailHarness({ events }: { events: string[] }) {
  const [state, setState] = useState<{ activeTab: ChangeDetailTabId; scrollTop: number }>({ activeTab: "requirements", scrollTop: 0 });
  return <ChangeDetailWorkspace changeId="change" stage="Running" summary={<span>summary</span>}
    labels={{ stageBook: "阶段", sections: "详情内容" }}
    tabLabels={{ definition: "定义", requirements: "需求与验收", runtime: "运行", history: "记录" }}
    viewState={state} onViewStateChange={setState}
    sections={[
      { id: "definition", label: "定义", content: <Probe name="definition" events={events} /> },
      { id: "requirements", label: "需求与验收", content: <Probe name="requirements" events={events} /> },
      { id: "runtime", label: "运行", content: <Probe name="runtime" events={events} /> },
      { id: "history", label: "记录", content: <Probe name="history" events={events} /> },
    ]} />;
}

function tab(scope: ParentNode, label: string) {
  return [...scope.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(item => item.textContent === label) ?? null;
}

test("first entry mounts only the selected Detail tab and retains its reading state", async () => {
  const events: string[] = [];
  container = document.body.appendChild(document.createElement("div"));
  await renderComponent(<DetailHarness events={events} />, { container });

  expect(container.querySelector('[data-probe="requirements"]')).not.toBeNull();
  expect(container.querySelector('[data-probe="definition"]')).toBeNull();
  expect(container.querySelector('[data-probe="runtime"]')).toBeNull();
  expect(container.querySelector('[data-probe="history"]')).toBeNull();
  expect(events).toEqual(["mount:requirements"]);

  container.querySelector<HTMLButtonElement>('[data-probe="requirements"]')!.click();
  await until(() => expect(container!.querySelector('[data-probe="requirements"]')!.textContent).toBe("requirements:1"));

  tab(container, "运行")!.click();
  await until(() => expect(container!.querySelector('[data-probe="runtime"]')).not.toBeNull());
  await until(() => expect(events.filter(event => event === "cleanup:requirements")).toHaveLength(1));
  expect(container.querySelector('[data-probe="requirements"]')).not.toBeNull();
  expect(container.querySelector('[data-probe="requirements"]')!.closest<HTMLElement>('[role="tabpanel"]')!.hidden).toBe(true);
  expect(container.querySelector('[data-probe="definition"]')).toBeNull();
  expect(container.querySelector('[data-probe="history"]')).toBeNull();

  tab(container, "需求与验收")!.click();
  await until(() => expect(container!.querySelector('[data-probe="requirements"]')!.textContent).toBe("requirements:1"));
  await until(() => expect(events.filter(event => event === "cleanup:runtime")).toHaveLength(1));
  expect(events.filter(event => event === "mount:requirements")).toHaveLength(2);
});

test("returning to Discussion reconnects the transcript across repeated workspace switches", async () => {
  const onUncaughtError = vi.fn();
  container = document.body.appendChild(document.createElement("div"));
  const props = assistantThreadFixtureProps({
    readOnly: true,
    events: [{
      eventId: "reply", sequence: 1, kind: "assistantMessage", content: "",
      parts: [{
        id: "reply-text", kind: "text", text: "Existing reply", status: "complete", toolName: null,
        arguments: null, argumentsTruncated: false, result: null, resultTruncated: false, actionExecutionId: null,
      }],
    }],
  });
  const render = (view: WorkspaceView) => renderComponent(
    <ChangeWorkspaceSurface view={view} header={null} stages={null}
      detail={<p>Change detail</p>} discussion={<AssistantThread {...props} />} preview={null} />,
    { container: container!, createRootOptions: { onUncaughtError } },
  );
  const transcript = () => container!.querySelector(".assistant-message-window");

  await render("chat");
  await until(() => expect(transcript()?.textContent ?? "").toContain("Existing reply"));
  const original = transcript();
  for (let visit = 0; visit < 2; visit += 1) {
    await render("detail");
    await until(() => expect(viewOf(transcript())?.hidden).toBe(true));
    await render("chat");
    await until(() => expect(viewOf(transcript())?.hidden).toBe(false));
    expect(transcript()).toBe(original);
    expect(transcript()?.textContent ?? "").toContain("Existing reply");
  }

  await cleanup();
  expect(onUncaughtError).not.toHaveBeenCalled();
});

test("a hidden conversation does not auto-read earlier history", async () => {
  mockIPC(async command => {
    if (command === "get_change_interactions" || command === "get_agent_interaction") return [];
    if (command === "get_agent_permission_attention") return [];
    if (command === "list_session_messages") return { messages: [], paused: false, error: null };
    if (command === "get_projection_invalidation_revision") return 1;
    throw new Error(`Unexpected IPC: ${command}`);
  }, { shouldMockEvents: true });
  const earlier = vi.fn(async () => false);
  container = document.body.appendChild(document.createElement("div"));
  const render = (active: boolean) => renderComponent(
    <ChatWorkspace active={active} embedded scope="change" changeContext={null} title="Change" chatLabel="chat"
      backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="archive" sessionViews={[]}>
      <AssistantThread {...assistantThreadFixtureProps({ projectId: "earlier", sessionId: "session", hasEarlier: true, onLoadEarlier: earlier })} />
    </ChatWorkspace>, { container: container! },
  );

  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  await render(false);
  await vi.advanceTimersByTimeAsync(100);
  vi.useRealTimers();
  expect(earlier).not.toHaveBeenCalled();

  await render(true);
  await until(() => expect(earlier).toHaveBeenCalled());
});
