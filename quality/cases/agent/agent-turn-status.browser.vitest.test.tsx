import "../../fixtures/browser/browser-component";
import { beforeEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";
import { mockIPC } from "@tauri-apps/api/mocks";
import { mountFixture } from "./fixtures/agent-turn-status/entry";
async function mount() {
  mockIPC(() => undefined, { shouldMockEvents: true });
  const container = document.body.appendChild(document.createElement("div"));
  container.id = "root";
  await mountFixture(container);
}

const turn = (
  id = "a",
  revision = 1,
  phase = "accepted",
  outcome: string | null = null,
) => ({
  id: `turn:${id}`,
  sessionId: `session:${id}`,
  eventId: `assistant:${id}`,
  startedAtMs: id === "a" ? 100 : 200,
  status:
    outcome === "completed" ? "completed" : outcome ? "failed" : "running",
  phase,
  outcome,
  revision,
  error: outcome ? "old error" : null,
});
const status = () => page.getBySelector(".assistant-turn-time__status-label");
test("stream routing renders first-turn and continuation content before settlement", async () => {
  vi.useRealTimers();
  const delta = (
    turn: string,
    text: string,
    streamSessionId = "session:owner",
    revision = 1,
  ) => ({
    sessionId: "session:owner",
    streamSessionId,
    eventId: `assistant:${turn}`,
    historySnapshotGeneration: 1,
    revision,
    sequence: turn === "turn:first" ? 0 : 1,
    partCount: 1,
    parts: [
      {
        index: 0,
        part: {
          id: "text",
          kind: "text",
          text,
          toolName: null,
          arguments: null,
          argumentsTruncated: false,
          result: null,
          resultTruncated: false,
          actionExecutionId: null,
          status: "running",
        },
        appendText: false,
      },
    ],
  });
  await (window as any).setView({
    id: null,
    streamId: "turn:first",
    active: true,
    events: [],
  });
  await ((value) => (window as any).deliver(value))(
    delta("turn:first", "首轮正在输出", "turn:first"),
  );
  await expect
    .element(page.getByText("首轮正在输出", { exact: true }))
    .toBeVisible();
  await (window as any).setView({ id: "session:owner" });
  await ((value) => (window as any).deliver(value))(
    delta("turn:first", "建立会话后继续输出", "turn:first", 2),
  );
  await expect
    .element(page.getByText("建立会话后继续输出", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getByText("首轮正在输出", { exact: true }).length)
    .toBe(0);
  await ((value) => (window as any).deliver(value))(
    delta("turn:run:continuation:1", "自动续轮实时内容"),
  );
  await expect
    .element(page.getByText("自动续轮实时内容", { exact: true }))
    .toBeVisible();
  await expect
    .poll(() => page.getBySelector(".assistant-message--assistant").length)
    .toBe(2);
  await (window as any).setView({ id: "session:other", events: [] });
  await ((value) => (window as any).deliver(value))(
    delta("turn:run:continuation:1", "不应串入其他会话"),
  );
  await expect
    .poll(() => page.getByText("不应串入其他会话", { exact: true }).length)
    .toBe(0);
});
beforeEach(async () => {
  await mount();
  await vi.waitFor(() => expect(Boolean((window as any).setView)).toBeTruthy());
  vi.useFakeTimers({
    toFake: [
      "Date",
      "setTimeout",
      "clearTimeout",
      "setInterval",
      "clearInterval",
    ],
  });
  vi.setSystemTime(Date.now() + 1000);
});
test("cancelling keeps the duration while removing the running indicator", async () => {
  await ((value) => (window as any).setView({ id: "session:a", turn: value, active: true }))({
    ...turn("a", 1, "streaming"),
    status: "cancelling",
  });
  await vi.advanceTimersByTimeAsync(200);
  await expect.poll(() => status().length).toBe(0);
  const value = page.getBySelector(".assistant-turn-time__value");
  await expect.poll(() => value.length).toBe(1);
  await expect.element(value).toMatchTextContent(/Working for/);
});
test("Codex context preparation follows the active Turn through tool updates and formal compaction", async () => {
  await ((value) =>
    (window as any).setView({ id: "session:a", turn: value, active: true }))(
    turn("a", 1, "streaming"),
  );
  const delta = (
    revision: number,
    contextPreparation: "contextCompaction" | null,
    parts: any[],
    partCount = parts.length,
  ) => ({
    sessionId: "session:a",
    streamSessionId: "session:a",
    eventId: "assistant:a",
    historySnapshotGeneration: 1,
    revision,
    sequence: 0,
    partCount,
    contextPreparation,
    parts,
  });
  const formalPart = {
    id: "compaction",
    kind: "toolCall",
    text: "",
    toolName: "Compact context",
    arguments: null,
    argumentsTruncated: false,
    result: "done",
    resultTruncated: false,
    actionExecutionId: null,
    status: "complete",
  };
  await ((value) => (window as any).deliver(value))(
    delta(1, "contextCompaction", [], 0),
  );
  await expect
    .element(
      page
        .getBySelector(".assistant-activity__item-label")
        .filter({ hasText: "Organizing context" }),
    )
    .toBeVisible();

  await ((value) => (window as any).deliver(value))(
    delta(
      2,
      "contextCompaction",
      [{ index: 0, part: formalPart, appendText: false }],
      1,
    ),
  );
  await expect
    .element(
      page
        .getBySelector(".assistant-activity__item-label")
        .filter({ hasText: "Organizing context" }),
    )
    .toBeVisible();

  await ((value) => (window as any).deliver(value))(delta(3, null, [], 1));
  await expect
    .poll(
      () =>
        page
          .getBySelector(".assistant-activity__item-label")
          .filter({ hasText: "Organizing context" }).length,
    )
    .toBe(0);

  await ((value) => (window as any).deliver(value))(
    delta(4, "contextCompaction", [], 1),
  );
  await expect
    .element(
      page
        .getBySelector(".assistant-activity__item-label")
        .filter({ hasText: "Organizing context" }),
    )
    .toBeVisible();
});
test("context preparation stays visible at the end of a long active message", async () => {
  document
    .getElementById("root")!
    .appendChild(
      Object.assign(document.createElement("style"), {
        textContent: `html,body,#root{height:100%;margin:0}.assistant-thread{height:100vh}.assistant-thread__viewport{height:240px;max-height:240px;overflow-y:auto!important}`,
      }),
    );
  const body = Array.from(
    { length: 70 },
    (_, index) =>
      `Progress ${index + 1}: ${"Working through repository detail. ".repeat(6)}`,
  ).join("\n\n");
  await (({ text, activeTurn }) =>
    (window as any).setView({
      id: "session:a",
      active: true,
      turn: activeTurn,
      events: [
        {
          eventId: "assistant:a",
          kind: "assistantMessage",
          content: text,
          parts: [],
        },
      ],
      contextPreparation: { eventId: "assistant:a", kind: "contextCompaction" },
    }))({ text: body, activeTurn: turn("a", 1, "streaming") });
  const viewport = page.getBySelector(".assistant-thread__viewport");
  const label = page
    .getBySelector(".assistant-activity__item-label")
    .filter({ hasText: "Organizing context" });
  await expect.element(label).toBeVisible();
  await ((element) => {
    element.scrollTop = element.scrollHeight;
  })(viewport.element());
  const geometry = await ((element) => {
    const viewportElement = element.closest(".assistant-thread__viewport")!;
    const hint = element.getBoundingClientRect();
    const view = viewportElement.getBoundingClientRect();
    return {
      maxScroll: viewportElement.scrollHeight - viewportElement.clientHeight,
      scrollTop: viewportElement.scrollTop,
      intersects:
        hint.bottom > view.top &&
        hint.top < view.bottom &&
        hint.right > view.left &&
        hint.left < view.right,
    };
  })(label.element());
  expect(geometry.maxScroll).toBeGreaterThan(0);
  expect(geometry.scrollTop).toBeGreaterThan(0);
  expect(geometry.intersects).toBe(true);
});
test("idle Turn emits no reads and a committed event wins a late older snapshot", async () => {
  await (window as any).setView({
    direct: false,
    id: "session:a",
    active: true,
  });
  await vi.advanceTimersByTimeAsync(350);
  expect(await (window as any).reads.length).toBe(1);
  await ((value) => (window as any).emit("sdable-agent-turn-updated", value))(
    turn("a", 3, "streaming"),
  );
  await expect
    .element(page.getBySelector("#fact"))
    .toMatchTextContent('"revision":3');
  await ((value) => (window as any).reads[0].resolve([value]))(turn("a", 1));
  await vi.advanceTimersByTimeAsync(150);
  await expect.element(status()).toHaveTextContent("Agent is working…");
  await expect
    .element(page.getBySelector("#fact"))
    .toMatchTextContent('"revision":3');
  expect(await (window as any).reads.length).toBe(1);
});
test("body arriving before the display threshold never flashes a transition", async () => {
  await ((value) => (window as any).setView({ turn: value, active: true }))(
    turn(),
  );
  await vi.advanceTimersByTimeAsync(100);
  await (window as any).setView({
    events: [
      {
        eventId: "assistant:a",
        kind: "assistantMessage",
        content: "Quick answer",
        parts: [],
      },
    ],
  });
  await vi.advanceTimersByTimeAsync(200);
  await expect
    .element(page.getByText("Quick answer", { exact: true }))
    .toBeVisible();
  await expect.poll(() => status().length).toBe(0);
});
vi.mock("../../../apps/desktop/src/lib/desktop", async (importOriginal) => ({
  ...(await importOriginal<
    typeof import("../../../apps/desktop/src/lib/desktop")
  >()),
  ...(await import("./fixtures/agent-turn-status/desktop")),
}));
