import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { AssistantActivity, type AssistantActivityProps } from "./AssistantActivity";
import { projectEvent } from "./presentation/projectEvent";
import { presentationWorkMetrics, resetPresentationWorkMetrics } from "./presentation/workMetrics";
import { messagePartFixture } from "../../../../../quality/fixtures/data/domain-data";
import { zhCN } from "../../i18n/locales/zh-CN";
import type { SessionEvent, SessionMessagePart } from "../../types/session";
import "../../styles/app.scss";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; });

function activityArgs(parts: SessionMessagePart[]) {
  const event: SessionEvent = { eventId: "history", sequence: 1, kind: "assistantMessage", content: "", parts };
  return projectEvent(event, undefined, "standard", true);
}

function argsFor(projection: ReturnType<typeof activityArgs>): AssistantActivityProps {
  const group = projection.groups.find(item => item.kind === "agentActivity");
  if (group?.kind !== "agentActivity") throw new Error("expected an activity group");
  return { args: { items: group.items, visibleItems: group.items, status: group.status,
    active: group.coverActive, hasDetail: group.detailCount > 0, cover: group.cover, staticCover: group.staticCover },
  copy: zhCN, disclosure: { groupOpen: () => true, setGroupOpen: () => undefined, itemOpen: () => false, setItemOpen: () => undefined } } as unknown as AssistantActivityProps;
}

test("all adapters use the same observed tool cover", async () => {
  const tool = messagePartFixture({ id: "tool", kind: "toolCall", status: "complete", text: "",
    toolName: "Read", arguments: "{}", result: "ok" });
  const reasoning = messagePartFixture({ id: "thought", kind: "reasoning", status: "complete", text: "thinking about files", toolName: null });
  for (const adapter of ["codex", "claude", "cursor", "opencode", "custom:local"]) {
    const projected = projectEvent({ eventId: adapter, sequence: 1, kind: "assistantMessage", content: "", parts: [tool, reasoning] },
      undefined, adapter, false);
    const projectedGroup = projected.groups.find(item => item.kind === "agentActivity");
    if (projectedGroup?.kind !== "agentActivity") throw new Error("expected activity group");
    expect(projectedGroup.cover?.id).toBe("tool");
    host = document.body.appendChild(document.createElement("div"));
    await renderReact(<AssistantActivity {...argsFor(projected)} />, { container: host! });
    expect(host.querySelector(".assistant-activity__item")?.textContent).toContain("Read");
    expect(host.querySelector(".assistant-activity__item")?.textContent).not.toContain("thinking about files");
    await cleanupReact();   host = undefined;
  }
});

test("a tail update renders only the changed activity item", async () => {
  const parts = Array.from({ length: 200 }, (_, index) =>
    messagePartFixture({ id: `tool:${index}`, kind: "toolCall", status: index === 199 ? "running" : "complete",
      text: "", toolName: "Read", arguments: "{}", result: "ok" }));
  const first = activityArgs(parts);
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantActivity {...argsFor(first)} />, { container: host! });
  const items = [...host.querySelectorAll(".assistant-activity__item")];
  expect(items).toHaveLength(200);
  expect(presentationWorkMetrics.mountedActivityItems).toBe(200);
  const firstNode = items[0];
  const middleNode = items[100];

  const changed = messagePartFixture({ id: "tool:199", kind: "toolCall", status: "complete", text: "",
    toolName: "Read", arguments: "{}", result: "finished" });
  const nextParts = parts.map((part, index) => index === 199 ? changed : part);
  resetPresentationWorkMetrics();
  const projection = projectEvent(
    { eventId: "history", sequence: 1, kind: "assistantMessage", content: "", parts: nextParts },
    undefined, "standard", true, first, 199);
  expect(presentationWorkMetrics.summaryScanItems).toBe(0);
  expect(presentationWorkMetrics.groupItemsCopied).toBeGreaterThan(0);
  expect(presentationWorkMetrics.groupItemsCopied).toBeLessThanOrEqual(128);
  const groupNode = host.querySelector<HTMLDetailsElement>("details.assistant-activity")!;
  groupNode.open = true;
  groupNode.dispatchEvent(new Event("toggle"));
  resetPresentationWorkMetrics();
  await renderReact(<AssistantActivity {...argsFor(projection)} />, { container: host! });
  expect(host.querySelector("details.assistant-activity")).toBe(groupNode);
  expect(groupNode.open).toBe(true);
  expect(presentationWorkMetrics.activityItemRenders).toBe(1);
  const updated = [...host.querySelectorAll(".assistant-activity__item")];
  expect(updated).toHaveLength(200);
  expect(updated[0]).toBe(firstNode);
  expect(updated[100]).toBe(middleNode);
  const group = projection.groups[0]!;
  if (group.kind !== "agentActivity") return;
  expect(group.activeCount).toBe(0);
  expect(group.cover?.id).toBe("tool:199");
  expect(host.querySelector(".assistant-activity__summary")?.textContent).toContain("Read");
});

test("只有当前区块的封面标题扫光，展开明细保持静态", async () => {
  const tool = (id: string, toolName: string) => messagePartFixture({ id, kind: "toolCall", status: "running" as const,
    text: "", toolName, arguments: "{}" });
  const projection = activityArgs([tool("a", "First"), tool("b", "Second")]);
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantActivity {...argsFor(projection)} />, { container: host! });
  const summary = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity__summary");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(summary.dataset.active).toBe("true");
  expect(summary.textContent).toContain("Second");
  const labels = [...host.querySelectorAll<HTMLElement>(".assistant-activity__content .assistant-activity__item-label")];
  expect(labels).toHaveLength(2);
  expect(labels.every(label => label.dataset.active !== "true")).toBe(true);
});

test("等待用户输入时单条工具标题保持静态", async () => {
  const tool = messagePartFixture({ id: "waiting", kind: "toolCall", status: "running" as const,
    text: "", toolName: "Read", arguments: "{}" });
  const projection = activityArgs([tool]);
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantActivity {...argsFor(projection)} titlePaused />, { container: host! });
  const label = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity__item-label");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(label.dataset.active).toBe("false");
});

test("等待用户输入时当前区块保留仍活跃工具但停止扫光", async () => {
  const running = messagePartFixture({ id: "a", kind: "toolCall", status: "running" as const,
    text: "", toolName: "Still running", arguments: "{}" });
  const finished = messagePartFixture({ id: "b", kind: "toolCall", status: "complete" as const,
    text: "", toolName: "Finished later", arguments: "{}", result: "done" });
  const projection = activityArgs([running, finished]);
  host = document.body.appendChild(document.createElement("div"));
  await renderReact(<AssistantActivity {...argsFor(projection)} titlePaused />, { container: host! });
  const summary = await vi.waitFor(() => {
    const node = host!.querySelector<HTMLElement>(".assistant-activity__summary");
    expect(node).not.toBeNull();
    return node!;
  });
  expect(summary.textContent).toContain("Still running");
  expect(summary.dataset.active).toBe("false");
});
