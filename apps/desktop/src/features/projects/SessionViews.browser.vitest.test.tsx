import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { mockIPC, clearMocks } from "@tauri-apps/api/mocks";

import { act, useEffect, useRef } from "react";
import { cleanup, render as renderView } from "vitest-browser-react/pure";
import { planRecord } from "../chat/definitionPlanTestFixtures";
import { ChatWorkspace } from "../chat/ChatWorkspace";
import { SessionViews } from "./SessionViews";
import type { SessionViewId } from "../../types/projection";
import { agentSessionFixture } from "../../../../../quality/fixtures/data/domain-data";

afterEach(async () => { await cleanup(); clearMocks(); });

test("Host membership alone creates ordered views and releases reads when switching sessions", async () => {
  const retain = vi.fn(() => release);
  const release = vi.fn();
  const mount = vi.fn();
  const unmount = vi.fn();
  const identities: object[] = [];
  function Conversation({ turn }: { turn: string }) {
    const identity = useRef({});
    identities.push(identity.current);
    useEffect(() => { mount(); return unmount; }, []);
    return <><p>turn {turn}</p><input aria-label="draft" defaultValue="原草稿" /></>;
  }
  const parent = agentSessionFixture({ id: "a", projectId: "p", adapter: "codex", status: "connected" });
  const child = agentSessionFixture({ id: "child", projectId: "p", adapter: "codex", status: "connected", parentSessionId: "a" });
  const node = document.body.appendChild(document.createElement("div"));
  const render = (id: string, views: SessionViewId[], turn = "first") => renderView(<ChatWorkspace key={id} sessionViews={views} embedded scope="global" changeContext={null} title={id} chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <SessionViews definition={{ records: [planRecord("known-plan", "known-unreadable")], identity: id, locale: "zh-CN", renderActions: () => null, materialRead: { loaded: true, loading: false, error: null }, retainMaterials: retain }}
      subsessions={{ session: parent, sessions: [parent, child], events: [], governanceEvents: [], locale: "zh-CN", onOpenSubagent: () => {}, active: true }}><p>thread {id}</p><Conversation turn={turn} /></SessionViews>
  </ChatWorkspace>, { container: node });
  await render("a", []);
  expect(retain).not.toHaveBeenCalled();
  expect(document.body.textContent).not.toContain("错误记录");
  const draft = node!.querySelector<HTMLInputElement>('[aria-label="draft"]')!;
  draft.focus(); await userEvent.fill(draft, "保留的草稿");
  const turnIdentity = { turn: "previous" };
  (draft as HTMLInputElement & { turnIdentity?: object }).turnIdentity = turnIdentity;
  await render("a", ["subsessions", "definition-plan"], "second");
  expect(mount).toHaveBeenCalledTimes(1); expect(unmount).not.toHaveBeenCalled();
  expect(identities.every(identity => identity === identities[0])).toBe(true);
  expect(node!.textContent).toContain("turn second");
  expect(node!.querySelector('[aria-label="draft"]')).toBe(draft);
  expect(document.activeElement).toBe(draft);
  expect(draft.value).toBe("保留的草稿");
  expect((draft as HTMLInputElement & { turnIdentity?: object }).turnIdentity).toBe(turnIdentity);
  await vi.waitFor(() => expect(retain).toHaveBeenCalledTimes(1));
  const area = node!.querySelector(".chat-workspace__domain-actions")!;
  expect([...area.querySelectorAll<HTMLButtonElement>(".definition-plan-entry > button:first-child, .subagent-sessions-trigger")].map(button => button.textContent?.trim())).toEqual([expect.stringContaining("方案"), expect.stringContaining("子会话")]);
  expect([...area.querySelectorAll<HTMLButtonElement>(".definition-plan-entry > button:first-child, .subagent-sessions-trigger")].find(button => button.textContent?.includes("方案"))?.disabled).toBe(true);
  await render("a", ["subsessions"], "third");
  expect(mount).toHaveBeenCalledTimes(1); expect(unmount).not.toHaveBeenCalled();
  expect(identities.every(identity => identity === identities[0])).toBe(true);
  expect(node!.querySelector('[aria-label="draft"]')).toBe(draft);
  expect(document.activeElement).toBe(draft);
  expect(draft.value).toBe("保留的草稿");
  expect((draft as HTMLInputElement & { turnIdentity?: object }).turnIdentity).toBe(turnIdentity);
  await userEvent.click(area.querySelector<HTMLButtonElement>(".subagent-sessions-trigger")!);
  expect(document.querySelector(".subagent-sessions-popover:not([data-closed])")).not.toBeNull();
  await render("a", ["subsessions", "definition-plan"]);
  expect(document.querySelector(".subagent-sessions-popover:not([data-closed])")).not.toBeNull();
  await render("b", []);
  expect(document.querySelector(".subagent-sessions-popover:not([data-closed])")).toBeNull(); expect(release).toHaveBeenCalled();
  expect(node!.textContent).toContain("thread b"); expect(node!.textContent).not.toContain("错误记录");
});

test("ideas share the session rail with active plan and subsession entries without replacing them", async () => {
  mockIPC(async command => {
    if (command === "read_project_ideas") return { points: [], topics: [], work: [], discrete: [], status: [], independent: false };
    if (command === "list_agent_turns") return [];
    throw new Error(command);
  }, { shouldMockEvents: true });
  const parent = agentSessionFixture({ id: "parent", projectId: "p", adapter: "codex", status: "connected" });
  const child = agentSessionFixture({ id: "child", projectId: "p", adapter: "codex", status: "connected", parentSessionId: "parent" });
  const node = document.body.appendChild(document.createElement("div"));
  node.style.width = "970px";
  const retain = vi.fn(() => vi.fn());
  await renderView(<ChatWorkspace sessionViews={["ideas", "definition-plan", "subsessions"]} ideaScope={{ project: "p", session: "parent", zh: true }} embedded scope="global" changeContext={null} title="parent" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <SessionViews definition={{ records: [planRecord("known-plan", "known-unreadable")], identity: "parent", locale: "zh-CN", renderActions: () => null, materialRead: { loaded: true, loading: false, error: null }, retainMaterials: retain }}
      subsessions={{ session: parent, sessions: [parent, child], events: [], governanceEvents: [], locale: "zh-CN", onOpenSubagent: () => {}, active: true }}><input aria-label="composer" /></SessionViews>
  </ChatWorkspace>, { container: node });
  await vi.waitFor(() => expect(retain).toHaveBeenCalledOnce());
  const plan = node.querySelector(".definition-plan-entry");
  const children = node.querySelector(".subagent-sessions-trigger");
  expect(plan).toBeTruthy();
  expect(children).toBeTruthy();
  await userEvent.click(node.querySelector<HTMLButtonElement>('[role="tab"][aria-label="想法"]')!);
  expect(plan?.closest("[hidden]")).toBeTruthy();
  await userEvent.keyboard("{ArrowRight}");
  expect(node.querySelector(".definition-plan-entry")).toBe(plan);
  expect(node.querySelector(".subagent-sessions-trigger")).toBe(children);
  expect(plan?.closest("[hidden]")).toBeNull();
  expect(retain).toHaveBeenCalledOnce();
});

test("child navigation retains parent pagination, expansion, scroll and focus without remounting composer", async () => {
  const reads = vi.fn();
  mockIPC(async command => { if (command === "list_agent_turns") { reads(); return []; } throw new Error(`Unexpected ${command}`); }, { shouldMockEvents: true });
  const mounted = vi.fn(), unmounted = vi.fn();
  function Composer() {
    useEffect(() => { mounted(); return unmounted; }, []);
    return <input aria-label="parent composer" defaultValue="待发送草稿" />;
  }
  const parent = agentSessionFixture({ id: "parent", projectId: "project", adapter: "codex", status: "connected" });
  const children = Array.from({ length: 12 }, (_, index) => agentSessionFixture({ id: `child-${String(index).padStart(2, "0")}`, projectId: "project", adapter: "codex", status: "connected", parentSessionId: "parent", title: `子任务 ${index}`, delegatedOrder: index }));
  const node = document.body.appendChild(document.createElement("div"));
  const render = (id: string, active: boolean) => renderView(<ChatWorkspace key={id} active={active} sessionViews={["subsessions"]} embedded scope="global" changeContext={null} title={id} chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <SessionViews definition={{ identity: id, locale: "zh-CN", renderActions: () => null }}
      subsessions={{ session: parent, sessions: [parent, ...children], events: [], governanceEvents: [], locale: "zh-CN", onOpenSubagent: () => {}, active }}><Composer /></SessionViews>
  </ChatWorkspace>, { container: node });
  await render("parent", true);
  const composer = node.querySelector<HTMLInputElement>('[aria-label="parent composer"]')!;
  await userEvent.fill(composer, "保留父会话草稿");
  await userEvent.click(node.querySelector<HTMLButtonElement>(".subagent-sessions-trigger")!);
  const panel = document.querySelector<HTMLDivElement>(".subagent-sessions-popover")!;
  await userEvent.click([...panel.querySelectorAll("button")].find(button => button.textContent?.includes("再显示十个子会话"))!);
  expect(panel.querySelectorAll(".compact-subagents")).toHaveLength(12);
  const toggle = panel.querySelector<HTMLButtonElement>('[data-session-id="child-00"] .compact-subagents__toggle')!;
  await userEvent.click(toggle); expect(toggle.getAttribute("aria-expanded")).toBe("true");
  panel.style.maxHeight = "120px"; panel.style.overflow = "auto";
  const focus = panel.querySelector<HTMLButtonElement>('[data-session-id="child-10"] .compact-subagents__name')!;
  focus.focus();
  focus.scrollIntoView({ block: "nearest" });
  panel.dispatchEvent(new Event("scroll"));
  const scroll = panel.scrollTop; expect(scroll).toBeGreaterThan(0);
  await render("parent", false);
  expect(mounted).toHaveBeenCalledTimes(1); expect(unmounted).not.toHaveBeenCalled();
  const readCount = reads.mock.calls.length;
  await act(async () => { window.dispatchEvent(new Event("focus")); });
  expect(reads).toHaveBeenCalledTimes(readCount);
  await render("parent", true);
  await vi.waitFor(() => expect(document.querySelector<HTMLDivElement>(".subagent-sessions-popover")?.scrollTop).toBeCloseTo(scroll, -1));
  const restored = document.querySelector<HTMLDivElement>(".subagent-sessions-popover")!;
  expect(restored.querySelectorAll(".compact-subagents")).toHaveLength(12);
  expect(restored.querySelector('[data-session-id="child-00"] .compact-subagents__toggle')?.getAttribute("aria-expanded")).toBe("true");
  await vi.waitFor(() => expect(document.activeElement).toBe(focus));
  expect(node.querySelector('[aria-label="parent composer"]')).toBe(composer);
  expect(composer.value).toBe("保留父会话草稿");
  await render("other", true);
  expect(node.querySelector(".subagent-sessions-trigger")?.getAttribute("aria-expanded")).toBe("false");
  expect(document.querySelector(".subagent-sessions-popover:not([data-closed])")).toBeNull();
});

test.each(["return", "membership"])("view entry DOM and keyboard order remains stable after %s", async mode => {
  mockIPC(async command => { if (command === "list_agent_turns") return []; throw new Error(`Unexpected ${command}`); }, { shouldMockEvents: true });
  const parent = agentSessionFixture({ id: "parent", projectId: "p", adapter: "codex", status: "connected" });
  const child = agentSessionFixture({ id: "child", projectId: "p", adapter: "codex", status: "connected", parentSessionId: "parent" });
  const node = document.body.appendChild(document.createElement("div"));
  const render = (active: boolean, views: SessionViewId[]) => renderView(<ChatWorkspace active={active} sessionViews={views} embedded scope="global" changeContext={null} title="parent" chatLabel="chat" backNavigation={null} viewTabs={null} lifecycle="established" archiveDisabled={false} archiveLabel="归档">
    <SessionViews definition={{ records: [planRecord("plan", "proposal", { review: { version: 1, locale: "zh-CN", title: "可读方案", description: "正文", documents: { proposal: "说明", design: "设计", tasks: "任务", specs: [] } } })], identity: "p:parent", locale: "zh-CN", renderActions: () => null }} subsessions={{ session: parent, sessions: [parent, child], events: [], governanceEvents: [], locale: "zh-CN", onOpenSubagent: () => {}, active }}><input aria-label="composer" /></SessionViews>
  </ChatWorkspace>, { container: node });
  const all: SessionViewId[] = ["definition-plan", "subsessions"];
  await render(true, mode === "return" ? all : ["subsessions"]);
  if (mode === "return") { await render(false, all); await render(true, all); } else await render(true, all);
  const check = async () => {
    const area = node!.querySelector(".chat-workspace__domain-actions")!;
    const buttons = [...area.querySelectorAll<HTMLButtonElement>("button")];
    expect(buttons.map(button => button.textContent?.trim())).toEqual([expect.stringContaining("方案"), expect.stringContaining("子会话")]);
    buttons[0]!.focus(); await userEvent.tab(); expect(document.activeElement).toBe(buttons[1]);
    await userEvent.click(buttons[0]!); expect(document.querySelector("dialog")?.open).toBe(true);
    await userEvent.keyboard("{Escape}"); await vi.waitFor(() => expect(document.activeElement).toBe(buttons[0]));
  };
  await check();
  if (mode === "membership") { await render(true, ["subsessions"]); await render(true, all); await check(); }
});
