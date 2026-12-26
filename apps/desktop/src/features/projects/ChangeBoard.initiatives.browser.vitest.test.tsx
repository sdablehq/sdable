import { container, t, openChange, range, reads, pageFor, renderBoard, mount, settleRun, headerLabels, counts } from "./ChangeBoard.columnStatus.fixture.test";
import { expect, test, vi } from "vitest";
import { page, userEvent } from "vitest/browser";
import { flushSync } from "react-dom";
import { cleanup as cleanupReact } from "vitest-browser-react/pure";
import { mockIPC } from "@tauri-apps/api/mocks";
import { emit } from "@tauri-apps/api/event";
import { blockedAction } from "../../lib/errors";

test("筛选或阶段分散时按连续可见分段显示同一专项短号", async () => {
  await mount("current");
  container!.style.width = "420px";
  const initiative = { initiativeId: "initiative:alpha", number: 12, title: "完整专项" };
  for (const read of reads.splice(0, reads.length)) {
    const original = pageFor(read.query, false);
    const card = original.items[0]!;
    const make = (id: string, grouped: boolean) => ({
      ...card, change: { ...card.change, id, title: id }, ...(grouped ? { initiative } : {}),
    });
    read.resolve({
      ...original,
      nextCursor: read.query.stage === "Draft" ? "draft-next" : null,
      items: read.query.stage === "Draft" ? [make("A", true), make("B", true), make("C", false), make("D", true)]
        : read.query.stage === "Running" ? [make("E", true)] : original.items,
    });
  }
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const draft = container!.querySelector(".board-column--draft")!;
  const running = container!.querySelector(".board-column--running")!;
  expect([...draft.querySelectorAll(".board-card__title")].map(title => title.textContent)).toEqual(["A", "B", "C", "D"]);
  expect([...draft.querySelectorAll(".board-initiative-card__open")].map(button => button.textContent)).toEqual(["#12", "#12"]);
  expect(running.querySelector(".board-initiative-card__open")?.textContent).toBe("#12");
  expect(draft.querySelectorAll(".board-initiative-card")).toHaveLength(2);
  const readInitiative = vi.fn((_payload: unknown) => ({
    initiativeId: initiative.initiativeId, title: "完整专项", description: "", status: "Active",
    members: ["A", "B", "D", "E"].map(id => ({ changeId: id, title: id, dependsOn: [], stage: id === "E" ? "Running" : "Draft" })),
    source: { initiativePlanId: initiative.initiativeId, versionId: "v", fingerprint: "fp" }, versions: [], mappings: [],
  }));
  flushSync(() => draft.querySelector<HTMLButtonElement>(".change-load-more")!.click());
  await vi.waitFor(() => expect(reads.length).toBe(1));
  const read = reads.shift()!;
  expect(read.query.cursor).toBe("draft-next");
  const nextPage = pageFor(read.query, false);
  const next = nextPage.items[0]!;
  read.resolve({ ...nextPage, items: [{ ...next, initiative, change: { ...next.change, id: "F", title: "F" } }] });
  await vi.waitFor(() => expect(draft.querySelectorAll(".board-initiative-card__open")).toHaveLength(3));
  expect([...draft.querySelectorAll(".board-card__title")].map(title => title.textContent)).toEqual(["A", "B", "C", "D", "F"]);
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return readInitiative(payload);
    if (command === "check_initiative_canvas") return null;
    throw new Error(command);
  }, { shouldMockEvents: true });
  const entry = draft.querySelector<HTMLButtonElement>(".board-initiative-card__open")!;
  // Keep the pointer off the segment whose position changed when the last page loaded.
  await userEvent.hover(draft.querySelector<HTMLElement>(".board-column__header")!);
  entry.focus({ preventScroll: true });
  await vi.waitFor(() => expect(document.querySelector(".tooltip-icon__popup")?.textContent).toBe("完整专项"));
  expect(container!.querySelectorAll(".board-initiative-card[data-linked]")).toHaveLength(4);
  expect(container!.querySelectorAll(".board-initiative-card[data-current]")).toHaveLength(1);
  expect(entry.closest("[data-current]")).not.toBeNull();
  entry.blur();
  await vi.waitFor(() => expect(container!.querySelectorAll(".board-initiative-card[data-linked]")).toHaveLength(0));
  entry.focus();
  await userEvent.keyboard("{Enter}");
  await vi.waitFor(() => expect(document.querySelector("dialog .initiative-canvas")?.textContent).toContain("E"));
  expect(readInitiative).toHaveBeenCalledWith({ projectId: "P", initiativeId: initiative.initiativeId });
});

test("空专项读取失败保留旧框，单独重试后替换，不重读看板列", async () => {
  const read = vi.fn()
    .mockRejectedValueOnce(new Error("initial read failed"))
    .mockReturnValueOnce([{ initiativeId: "i1", number: 1, title: "原专项" }])
    .mockRejectedValueOnce(new Error("empty read failed"))
    .mockReturnValueOnce([{ initiativeId: "i2", number: 2, title: "新专项" }]);
  await mount("current", range, undefined, read);
  await settleRun(false);
  const frame = () => container!.querySelector(".board-empty-initiative")?.textContent;
  await expect.element(page.getByText("无法读取空专项")).toBeVisible();
  expect(frame()).toBeUndefined();
  await userEvent.click(page.getByRole("button", { name: t.changePageRetry }));
  await vi.waitFor(() => expect(frame()).toBe("#1原专项"));
  expect(reads).toHaveLength(0);
  await emit("sdable-change-summaries-changed", { projectId: "P", revision: 1, membership: true });
  await vi.waitFor(() => expect(read).toHaveBeenCalledTimes(3));
  await expect.element(page.getByText("无法读取空专项")).toBeVisible();
  expect(frame()).toBe("#1原专项");
  const previous = reads.length;
  await userEvent.click(page.getByRole("button", { name: t.changePageRetry }));
  await vi.waitFor(() => expect(frame()).toBe("#2新专项"));
  expect(reads).toHaveLength(previous);
  expect(read).toHaveBeenCalledTimes(4);
  expect(container!.querySelector("[role=alert]")).toBeNull();
});

async function tabToInitiative(previous: HTMLElement, button: HTMLElement) {
  previous.focus();
  await userEvent.tab();
  expect(document.activeElement).toBe(button);
  const style = getComputedStyle(button);
  expect([style.outlineStyle, style.outlineWidth, style.outlineOffset]).toEqual(["solid", "2px", "2px"]);
  await Promise.all(button.closest(".board-initiative-card")?.getAnimations({ subtree: true }).map(animation => animation.finished) ?? []);
  const bounds = button.getBoundingClientRect();
  const clip = container!.getBoundingClientRect();
  const clearance = Math.min(bounds.left - clip.left, clip.right - bounds.right, bounds.top - clip.top,
    clip.bottom - bounds.bottom, container!.querySelector(".board-card-shell")!.getBoundingClientRect().top - bounds.bottom);
  console.info("initiative focus", button.className, button.textContent, bounds.width, bounds.height, style.outlineWidth, style.outlineOffset, clearance);
  expect(Math.min(bounds.width, bounds.height)).toBeGreaterThanOrEqual(24);
  expect(clearance).toBeGreaterThanOrEqual(4);
}

test.each([0, 100])("只有一段且另有 %i 个空专项，真实拖至空列移出，重开后按原 id 打开并拖回", async count => {
  const first = Array.from({ length: count }, (_, i) => ({ initiativeId: `i${i}`, number: i + 1, title: `目标 ${i}` }));
  const initiative = { initiativeId: "i-last", number: count + 1, title: "末项" };
  const member = { changeId: "card-Draft", title: "Existing Draft", dependsOn: [], stage: "Draft" };
  let members = [member];
  const record = () => ({
    ...initiative, description: "目标", status: "Active", ready: false, canSetPrepared: true, members,
    source: { initiativePlanId: "plan", versionId: "v", fingerprint: "fp" }, versions: [], currentVersion: null, mappings: [],
  });
  const readEmpty = vi.fn(() => members.length ? first : [...first, initiative]);
  const readCanvas = vi.fn((_payload: unknown) => record());
  const update = vi.fn((payload: unknown) => {
    const incoming = (payload as { members: unknown[] }).members;
    members = incoming.length ? [member] : [];
    return record();
  });
  await mount("current", range, undefined, (command, payload) => {
    if (command === "read_empty_initiatives") return readEmpty();
    if (command === "read_initiative_canvas") return readCanvas(payload);
    if (command === "check_initiative_canvas") return null;
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  });
  container!.style.cssText = "width: 760px; height: 380px; overflow: auto; padding: 8px";
  const frames = () => container!.querySelectorAll<HTMLElement>(".board-empty-initiative");
  const segment = () => container!.querySelector<HTMLElement>(".board-initiative-card__open");
  const card = () => container!.querySelector<HTMLElement>(".board-card__title")!;
  async function refresh() {
    await vi.waitFor(() => expect(reads).toHaveLength(4));
    for (const read of reads.splice(0)) {
      const base = pageFor(read.query, false);
      const items = read.query.stage === "Draft" ? [{ ...base.items[0]!, ...(members.length ? { initiative } : {}) }] : [];
      read.resolve({ ...base, items, matchedCount: items.length, totalCount: items.length });
    }
    await vi.waitFor(() => {
      expect(headerLabels()).toEqual([]);
      expect(counts()).toEqual(["1 / 1", "0 / 0", "0 / 0"]);
      expect(frames()).toHaveLength(members.length ? count : count + 1);
      expect(segment()?.textContent).toBe(members.length ? `#${initiative.number}` : undefined);
    });
  }
  await refresh();
  card().scrollIntoView({ block: "center" });
  const emptyColumn = container!.querySelector<HTMLElement>(".board-column--running .board-column__cards")!;
  const drops: (Element | null)[] = [];
  container!.addEventListener("drop", event => {
    if (event.isTrusted) drops.push(document.elementFromPoint(event.clientX, event.clientY));
  }, true);
  await userEvent.dragAndDrop(card(), emptyColumn, { timeout: 2000 });
  expect(drops[0]).toBe(emptyColumn);
  expect(update).not.toHaveBeenCalled();
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  await refresh();
  expect(update).toHaveBeenNthCalledWith(1, expect.objectContaining({ initiativeId: initiative.initiativeId, members: [] }));
  expect(readEmpty).toHaveBeenCalledTimes(2);
  await cleanupReact();
  document.body.append(container!);
  await renderBoard("current", range);
  await refresh();
  expect(readEmpty).toHaveBeenCalledTimes(3);
  const frame = frames()[count]!;
  expect(frame.textContent).toBe(`#${initiative.number}末项`);
  card().scrollIntoView({ block: "center" });
  const previous = () => frames()[count - 1] ?? container!.querySelector<HTMLElement>(".board-column__header button")!;
  await tabToInitiative(previous(), frame);
  readCanvas.mockClear();
  await userEvent.keyboard("{Enter}");
  await expect.element(page.getByText("此专项暂无成员。")).toBeVisible();
  expect(readCanvas).toHaveBeenCalledWith({ projectId: "P", initiativeId: initiative.initiativeId });
  expect(document.querySelector(".initiative-workspace")?.getAttribute("data-initiative-id")).toBe(initiative.initiativeId);
  await userEvent.keyboard("{Escape}");
  await vi.waitFor(() => expect(document.querySelector("dialog[open]")).toBeNull());
  await userEvent.dragAndDrop(card(), frame, { timeout: 2000 });
  expect(drops[1]?.closest(".board-empty-initiative")).toBe(frame);
  await userEvent.click(page.getByRole("dialog", { name: "纳入专项" }).getByRole("button", { name: "纳入专项" }));
  await refresh();
  expect(update).toHaveBeenNthCalledWith(2, expect.objectContaining({ initiativeId: initiative.initiativeId,
    members: [{ changeId: member.changeId, dependsOn: [] }] }));
  expect(readEmpty).toHaveBeenCalledTimes(4);
  expect(update).toHaveBeenCalledTimes(2);
  expect(card().closest(".board-initiative-card")?.getAttribute("data-initiative")).toBe(initiative.initiativeId);
  await tabToInitiative(previous(), segment()!);
});

test.each([true, false])("专项只读错误可键盘关闭并留在原列表，移出=%s", async remove => {
  const initiative = { initiativeId: "i", number: 1, title: "一号" };
  const calls: unknown[] = [];
  await mount("current", range, undefined, (command, args) => {
    if (command === "read_empty_initiatives") return remove ? [] : [initiative];
    calls.push([command, args]);
    throw new Error("read failed " + "detail ".repeat(500));
  });
  for (const read of reads.splice(0)) {
    const result = pageFor(read.query, false);
    if (remove && read.query.stage === "Draft") result.items[0]!.initiative = initiative;
    if (read.query.stage === "Running") result.items = [];
    read.resolve(result);
  }
  await vi.waitFor(() => expect(headerLabels()).toEqual([]));
  const card = container!.querySelector<HTMLElement>(".board-column--draft .board-card")!;
  const target = container!.querySelector<HTMLElement>(remove ? ".board-column--running .board-column__cards" : ".board-empty-initiative")!;
  await userEvent.dragAndDrop(card.querySelector(".board-card__title")!, target);
  const dialog = page.getByRole("dialog", { name: "无法读取专项" });
  await expect.element(dialog).toBeVisible();
  const close = dialog.element().querySelector("header .dialog-close-button")!;
  expect(dialog.getByRole("button", { name: t.close, exact: true }).elements()).toEqual([close]);
  expect(document.activeElement).toBe(close);
  expect(dialog.element().querySelector(".dialog-reading-body .error-projection")).not.toBeNull();
  const surface = close.closest(".confirmation-card")!.getBoundingClientRect(), box = close.getBoundingClientRect();
  expect([box.top - surface.top, surface.right - box.right]).toEqual([12, 12]);
  await userEvent.keyboard(remove ? "{Escape}" : "{Enter}");
  await expect.element(dialog).not.toBeInTheDocument();
  expect(calls).toEqual([["read_initiative_canvas", { projectId: "P", initiativeId: "i" }]]);
  await userEvent.click(card);
  expect(openChange).toHaveBeenCalledExactlyOnceWith(expect.objectContaining({ id: "card-Draft" }));
});

function dragStart(target: HTMLElement) {
  const dataTransfer = new DataTransfer();
  target.dispatchEvent(new DragEvent("dragstart", { bubbles: true, cancelable: true, dataTransfer }));
  return dataTransfer;
}

test("Draft 列按短号显示零成员专项矮框，确认后按完整基准纳入", async () => {
  await mount("current", range, undefined, () => [
    { initiativeId: "initiative:b", number: 12, title: "专项 B" },
    { initiativeId: "initiative:a", number: 3, title: "专项 A" },
  ]);
  await settleRun(false);
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect([...draft.querySelectorAll(".board-empty-initiative")].map(frame => frame.textContent))
    .toEqual(["#3专项 A", "#12专项 B"]));
  expect(draft.querySelector(".board-column__count")?.textContent).toBe("3 / 5");
  const record = {
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: true,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [], versions: [], currentVersion: null, mappings: [],
  };
  const update = vi.fn((_payload: unknown) => record);
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return record;
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const frame = draft.querySelector<HTMLElement>(".board-empty-initiative")!;
  const draftCards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(draftCards.getAttribute("data-initiative-drag")).toBe("include"));
  frame.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  await vi.waitFor(() => expect(frame.getAttribute("data-drop-target")).toBe("true"));
  frame.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  const dialog = page.getByRole("dialog", { name: "纳入专项" });
  await expect.element(dialog.getByText("Existing Draft → 专项 A")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: "取消" }));
  expect(update).not.toHaveBeenCalled();
  frame.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  await userEvent.click(page.getByRole("dialog", { name: "纳入专项" }).getByRole("button", { name: "纳入专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  expect(update).toHaveBeenCalledWith(expect.objectContaining({
    initiativeId: "initiative:a",
    members: [{ changeId: "card-Draft", dependsOn: [] }],
    basis: { title: "专项 A", description: "目标", members: [], memberStages: {} },
  }));
});

test("移出成员同时清理相连依赖，依据变化时展示当前事实并重新确认", async () => {
  await mount("current");
  for (const read of reads.splice(0, reads.length)) {
    const base = pageFor(read.query, false);
    const card = base.items[0]!;
    read.resolve(read.query.stage === "Draft"
      ? { ...base, items: [{ ...card, initiative: { initiativeId: "initiative:a", number: 3, title: "专项 A" }, change: { ...card.change, id: "member", title: "Member" } }] }
      : base);
  }
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect(draft.querySelector(".board-initiative-card")).not.toBeNull());
  const original = {
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: true,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [
      { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
      { changeId: "other", title: "Other", dependsOn: ["member"], stage: "Draft" },
    ], versions: [], currentVersion: null, mappings: [],
  };
  const current = { ...original, members: [
    { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
    { changeId: "other", title: "Other", dependsOn: [], stage: "Draft" },
  ] };
  const readsDone: unknown[] = [];
  const update = vi.fn((_payload: unknown) => {
    if (update.mock.calls.length === 1) throw blockedAction(1, "initiative changed");
    return original;
  });
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") { readsDone.push(command); return readsDone.length === 1 ? original : current; }
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const cards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(cards.getAttribute("data-initiative-drag")).toBe("remove"));
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  await vi.waitFor(() => expect(cards.getAttribute("data-drop-target")).toBe("true"));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  const dialog = page.getByRole("dialog", { name: "移出专项" });
  await expect.element(dialog.getByText("Member → 专项 A")).toBeVisible();
  await expect.element(dialog.getByText("移出后将解除该变更的相连依赖。")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: "移出专项" }));
  await expect.element(dialog.getByText("确认依据已变化", { exact: false })).toBeVisible();
  await expect.element(dialog.getByText("Other")).toBeVisible();
  await userEvent.click(dialog.getByRole("button", { name: "移出专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(2));
  expect(update.mock.calls[1]?.[0]).toMatchObject({
    initiativeId: "initiative:a",
    members: [{ changeId: "other", dependsOn: [] }],
    basis: { members: [{ changeId: "member", dependsOn: [] }, { changeId: "other", dependsOn: [] }] },
  });
});

test("移出最后一个未完成成员时追加完成确认，取消保留原图", async () => {
  await mount("current");
  for (const read of reads.splice(0, reads.length)) {
    const base = pageFor(read.query, false);
    const card = base.items[0]!;
    read.resolve(read.query.stage === "Draft"
      ? { ...base, items: [{ ...card, initiative: { initiativeId: "initiative:a", number: 3, title: "专项 A" }, change: { ...card.change, id: "member", title: "Member" } }] }
      : base);
  }
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect(draft.querySelector(".board-initiative-card")).not.toBeNull());
  const record = {
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: false,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [
      { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
      { changeId: "other", title: "Other", dependsOn: ["member"], stage: "Done" },
    ], versions: [], currentVersion: null, mappings: [],
  };
  const update = vi.fn((_payload: unknown) => record);
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") return record;
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const cards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(cards.getAttribute("data-initiative-drag")).toBe("remove"));
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  const completion = page.getByRole("dialog", { name: "移除并完成专项" });
  await expect.element(completion.getByText("「专项 A」将解除活动归属并转为已完成", { exact: false })).toBeVisible();
  expect(update).not.toHaveBeenCalled();
  await userEvent.click(completion.getByRole("button", { name: "取消" }));
  await expect.element(completion).not.toBeInTheDocument();
  expect(update).not.toHaveBeenCalled();

  const again = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer: again }));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: again }));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  await userEvent.click(page.getByRole("dialog", { name: "移除并完成专项" }).getByRole("button", { name: "移除并完成专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  expect(update).toHaveBeenCalledWith(expect.objectContaining({
    initiativeId: "initiative:a",
    members: [{ changeId: "other", dependsOn: [] }],
  }));
});

test("成员在拖放与确认之间完成时仍要求完成确认且不提交", async () => {
  await mount("current");
  for (const read of reads.splice(0, reads.length)) {
    const base = pageFor(read.query, false);
    const card = base.items[0]!;
    read.resolve(read.query.stage === "Draft"
      ? { ...base, items: [{ ...card, initiative: { initiativeId: "initiative:a", number: 3, title: "专项 A" }, change: { ...card.change, id: "member", title: "Member" } }] }
      : base);
  }
  const draft = container!.querySelector<HTMLElement>(".board-column--draft")!;
  await vi.waitFor(() => expect(draft.querySelector(".board-initiative-card")).not.toBeNull());
  const record = (otherStage: "Draft" | "Done") => ({
    initiativeId: "initiative:a", title: "专项 A", description: "目标", status: "Active", ready: false, canSetPrepared: false,
    source: { initiativePlanId: "initiative:a", versionId: "v", fingerprint: "fp" },
    members: [
      { changeId: "member", title: "Member", dependsOn: [], stage: "Draft" },
      { changeId: "other", title: "Other", dependsOn: ["member"], stage: otherStage },
    ], versions: [], currentVersion: null, mappings: [],
  });
  let readCount = 0;
  const update = vi.fn((_payload: unknown) => record("Done"));
  mockIPC((command, payload) => {
    if (command === "read_initiative_canvas") {
      readCount++;
      return record(readCount === 1 ? "Draft" : "Done");
    }
    if (command === "update_initiative") return update(payload);
    throw new Error(command);
  }, { shouldMockEvents: true });
  const dataTransfer = dragStart(draft.querySelector<HTMLElement>(".board-card-shell")!);
  const cards = draft.querySelector<HTMLElement>(".board-column__cards")!;
  await vi.waitFor(() => expect(cards.getAttribute("data-initiative-drag")).toBe("remove"));
  cards.dispatchEvent(new DragEvent("dragover", { bubbles: true, cancelable: true, dataTransfer }));
  cards.dispatchEvent(new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer }));
  await userEvent.click(page.getByRole("dialog", { name: "移出专项" }).getByRole("button", { name: "移出专项" }));
  const completion = page.getByRole("dialog", { name: "移除并完成专项" });
  await expect.element(completion).toBeVisible();
  expect(update).not.toHaveBeenCalled();
  await userEvent.click(completion.getByRole("button", { name: "移除并完成专项" }));
  await vi.waitFor(() => expect(update).toHaveBeenCalledTimes(1));
  expect(update.mock.calls[0]?.[0]).toMatchObject({
    initiativeId: "initiative:a",
    members: [{ changeId: "other", dependsOn: [] }],
    basis: { memberStages: { member: "Draft", other: "Done" } },
  });
});
