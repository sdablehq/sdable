import { act } from "react";
import { afterEach, expect, onTestFinished, test, vi } from "vitest";
import { clearMocks, mockIPC } from "@tauri-apps/api/mocks";
import { cleanup as cleanupReact, render as renderReact, type RenderResult } from "vitest-browser-react/pure";
import { AssistantThread } from "./AssistantThread";
import appStyles from "../../styles/app.scss?inline";
import { assistantThreadFixtureProps } from "../../../../../quality/fixtures/data/assistant-thread";
import { sessionRealtimeSnapshot } from "../../../../../quality/fixtures/data/session-realtime";
import {
  resetMarkdownRenderMetrics,
  markdownRenderMetrics,
  markdownComponents,
} from "./AssistantMarkdown";
import { MarkdownView } from "../../components/ui/MarkdownView";
import {
  markdownWorkMetrics,
  resetMarkdownWorkMetrics,
} from "./presentation/markdownBlocks";
import {
  WorkerMarkdownBody,
  markdownViewMetrics,
} from "./presentation/markdownView";
import type { AgentTurn, SessionEvent } from "../../types/session";
import { ChatRenderCacheProvider } from "../../components/ui/chatRenderCache";

import { MarkdownPreparationProvider, MarkdownWaiting } from "./presentation/markdownPreparation";

const fixtureContentTokens = new WeakMap<object, Map<string, object>>();
function fixtureContentToken(scope: object, text: string): object {
  let values = fixtureContentTokens.get(scope);
  if (!values) {
    values = new Map();
    fixtureContentTokens.set(scope, values);
  }
  let token = values.get(text);
  if (!token) {
    token = {};
    values.set(text, token);
  }
  return token;
}
let host: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
  host = undefined;
  clearMocks();
});

function mockMarkdownIPC() {
  mockIPC(
    async (command, args) => {
      if (command === "read_session_realtime_snapshot")
        return sessionRealtimeSnapshot({
          sessionId: (args as { sessionId?: string }).sessionId ?? "session",
          interactions: [],
        });
      if (command === "list_session_messages")
        return { messages: [], paused: false, error: null };
      if (
        command === "get_agent_interaction" ||
        command === "get_agent_permission_attention"
      )
        return [];
      if (command === "get_projection_invalidation_revision") return 1;
      throw new Error(`Unexpected IPC: ${command}`);
    },
    { shouldMockEvents: true },
  );
}

const turn: AgentTurn = {
  id: "turn",
  sessionId: "session",
  eventId: "message",
  model: null,
  reasoningEffort: null,
  serviceTier: null,
  actionExecutionId: null,
  permissionMode: null,
  inputFingerprint: null,
  status: "running",
  phase: "streaming",
  outcome: null,
  providerTurnId: null,
  startedAtMs: 1_000,
  finishedAtMs: null,
  error: null,
  revision: 1,
};

function event(
  text: string,
  status: "running" | "complete" = "running",
): SessionEvent {
  return {
    eventId: "message",
    sequence: 1,
    kind: "assistantMessage",
    content: "",
    parts: [
      {
        id: "body",
        kind: "text",
        text,
        status,
        toolName: null,
        arguments: null,
        argumentsTruncated: false,
        result: null,
        resultTruncated: false,
        actionExecutionId: null,
      },
    ],
  };
}

async function render(text: string) {
  (await renderReact(<AssistantThread
        {...assistantThreadFixtureProps({
          sessionId: "session",
          events: [event(text)],
          isRunning: true,
          turn,
        })}
      />, { container: host! }));
}

async function renderSettled(text: string) {
  (await renderReact(<AssistantThread
        {...assistantThreadFixtureProps({
          sessionId: "session",
          events: [event(text, "complete")],
          isRunning: false,
          turn: null,
        })}
      />, { container: host! }));
}

test("settled visible blocks reuse parsed content for the same retained scope", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const scope = {};
  const text = "First **paragraph**\n\nSecond paragraph";
  const view = (identity: object) => (
    <ChatRenderCacheProvider scope={identity}>
      <AssistantThread
        {...assistantThreadFixtureProps({
          sessionId: "session",
          events: [event(text, "complete")],
          isRunning: false,
          turn: null,
        })}
      />
    </ChatRenderCacheProvider>
  );
  resetMarkdownRenderMetrics();
  (await renderReact(view(scope), { container: host! }));
  await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain("Second paragraph");
  const count = markdownRenderMetrics.parseCalls;
  expect(count).toBeGreaterThan(0);
  (await renderReact(null, { container: host! }));
  (await renderReact(view(scope), { container: host! }));
  await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain("Second paragraph");
  expect(markdownRenderMetrics.parseCalls).toBe(count);
  (await renderReact(null, { container: host! }));
  (await renderReact(view({}), { container: host! }));
  await expect.poll(() => host!.textContent, { timeout: 8_000 }).toContain("Second paragraph");
  expect(markdownRenderMetrics.parseCalls).toBeGreaterThan(count);
});

test("long settled text parses only groups near the viewport on initial mount", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  host.style.height = "400px";
  const text = Array.from(
    { length: 200 },
    (_, i) => `Paragraph ${i} ${"long text ".repeat(100)}`,
  ).join("\n\n");
  resetMarkdownRenderMetrics();
  (await renderReact(<ChatRenderCacheProvider scope={{}}>
        <AssistantThread
          {...assistantThreadFixtureProps({
            sessionId: "session",
            events: [event(text, "complete")],
            isRunning: false,
            turn: null,
          })}
        />
      </ChatRenderCacheProvider>, { container: host! }));
  const viewport = host.querySelector<HTMLElement>(
    ".assistant-thread__viewport",
  )!;
  viewport.style.height = "300px";
  viewport.style.overflow = "auto";
  await vi.waitFor(
    () => expect(markdownRenderMetrics.parsedCharacters).toBeGreaterThan(0),
    { timeout: 60_000 },
  );
  expect(markdownRenderMetrics.parsedCharacters).toBeLessThan(text.length / 2);
}, 90_000);

test.each([
  ["single paragraph", "word ".repeat(40_000)],
  [
    "reference definition",
    `${Array.from({ length: 200 }, (_, i) => `Paragraph ${i} ${"word ".repeat(200)}`).join("\n\n")}\n\n[ref]: https://example.com\n\n[ref]`,
  ],
])(
  "long settled %s waits for correct rich text in a background Worker",
  async (label, text) => {
    mockMarkdownIPC();
    host = document.body.appendChild(document.createElement("div"));

    host.style.height = "400px";
    resetMarkdownRenderMetrics();
    (await renderReact(<ChatRenderCacheProvider scope={{}}>
          <AssistantThread
            {...assistantThreadFixtureProps({
              sessionId: "session",
              events: [event(text, "complete")],
              isRunning: false,
              turn: null,
            })}
          />
        </ChatRenderCacheProvider>, { container: host! }));
    const viewport = host.querySelector<HTMLElement>(
      ".assistant-thread__viewport",
    )!;
    viewport.style.height = "300px";
    viewport.style.overflow = "auto";
    await vi.waitFor(() =>
      expect(host!.querySelector("[data-markdown-waiting]")).not.toBeNull(),
    );
    expect(host.querySelector(".assistant-markdown p")).toBeNull();
    await vi.waitFor(
      () => expect(host!.querySelector(".assistant-markdown p")).not.toBeNull(),
      { timeout: 180_000 },
    );
    expect(host.querySelector("[data-markdown-waiting]")).toBeNull();
    await vi.waitFor(() =>
      expect(host!.querySelector(".assistant-markdown p")?.textContent).toMatch(
        /^(word |Paragraph)/,
      ),
    );
    if (label === "reference definition") {
      viewport.scrollTop = viewport.scrollHeight;
      viewport.dispatchEvent(new Event("scroll"));
      await vi.waitFor(
        () =>
          expect(
            host!.querySelector("a[href='https://example.com/']"),
          ).not.toBeNull(),
        { timeout: 10_000 },
      );
    }
  },
  180_000,
);

test("a later reference definition controls the first visible link without changing rich text", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const text =
    "**Bold** [documentation][guide] and `code`.\n\nLater content.\n\n[guide]: https://example.com/docs";
  (await renderReact(<ChatRenderCacheProvider scope={{}}>
        <AssistantThread
          {...assistantThreadFixtureProps({
            sessionId: "session",
            events: [event(text, "complete")],
            isRunning: false,
            turn: null,
          })}
        />
      </ChatRenderCacheProvider>, { container: host! }));
  await vi.waitFor(() =>
    expect(
      host!.querySelector("a[href='https://example.com/docs']"),
    ).not.toBeNull(),
  );
  expect(host!.querySelector("strong")?.textContent).toBe("Bold");
  expect(host!.querySelector("code")?.textContent).toBe("code");
});

test("committed rich blocks keep the whole-body generating state while the tail streams", async () => {
  mockMarkdownIPC();
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  host = document.body.appendChild(document.createElement("div"));

  const text =
    "Intro paragraph\n\n```mermaid\nflowchart LR\nA --> B\n```\n\n```ts\nconst answer = 42;\n```\n\n[docs](https://example.com)\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\nstreaming tail";
  await render(text);
  await vi.waitFor(() => expect(host!.textContent).toContain("streaming tail"));
  const mermaid = await vi.waitFor(() => {
    const element = host!.querySelector<HTMLElement>(".mermaid-diagram");
    expect(element).not.toBeNull();
    return element!;
  });
  expect(mermaid.textContent).toContain("内容生成中");
  expect(mermaid.querySelector(".mermaid-diagram__viewport svg")).toBeNull();
  const referenceHost = document.body.appendChild(
    document.createElement("div"),
  );
  let referenceRoot: RenderResult | undefined;
  (referenceRoot = await renderReact(<MarkdownView content={text} generating />, { container: referenceHost! }));
  const reference =
    referenceHost.querySelector<HTMLElement>(".mermaid-diagram")!;
  expect(reference.textContent).toContain("内容生成中");
  expect(reference.querySelector(".mermaid-diagram__viewport svg")).toBeNull();
  await referenceRoot?.unmount();
  referenceHost.remove();

  expect(host!.querySelector('a[href^="https://example.com"]')).not.toBeNull();
  expect(host!.querySelector(".markdown-table table")).not.toBeNull();
  const copyButton = host!.querySelector<HTMLButtonElement>(
    ".assistant-code-header button",
  );
  expect(copyButton).not.toBeNull();
  copyButton!.click();
  await vi.waitFor(() =>
    expect(copied).toHaveBeenCalledWith("const answer = 42;\n"),
  );

  await renderSettled(text);
  await vi.waitFor(
    () =>
      expect(
        host!.querySelector(".mermaid-diagram__viewport svg"),
      ).not.toBeNull(),
    { timeout: 10_000 },
  );
  expect(host!.textContent).not.toContain("内容生成中");

  await render("replacement only");
  await vi.waitFor(() =>
    expect(host!.textContent).toContain("replacement only"),
  );
  expect(host!.querySelector(".mermaid-diagram")).toBeNull();
  expect(host!.querySelector(".markdown-table")).toBeNull();
  expect(host!.textContent).not.toContain("const answer");
});

test("a growing answer keeps committed blocks and only parses the active tail", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const intro = "Intro paragraph with a [link](https://example.com).";
  const code = "```ts\nconst answer = 42;\n```";
  const table = "| name | value |\n| --- | --- |\n| a | 1 |";
  const text = `${intro}\n\n${code}\n\n${table}\n\nstreaming tail`;
  await render(text);
  await vi.waitFor(() => expect(host!.textContent).toContain("streaming tail"));
  await vi.waitFor(() =>
    expect(host!.querySelector(".markdown-table")).not.toBeNull(),
  );
  const firstParagraph = host!.querySelector<HTMLElement>(
    ".assistant-markdown p",
  );
  const codeBlock = host!.querySelector<HTMLElement>(".assistant-markdown pre");
  const tableView = host!.querySelector<HTMLElement>(".markdown-table");
  expect(firstParagraph).toBeTruthy();
  expect(codeBlock).toBeTruthy();
  expect(tableView).toBeTruthy();
  expect(host!.querySelector(".assistant-code-header button")).toBeTruthy();

  resetMarkdownRenderMetrics();
  resetMarkdownWorkMetrics();
  await render(`${text} continued`);
  await vi.waitFor(() =>
    expect(host!.textContent).toContain("streaming tail continued"),
  );
  expect(markdownRenderMetrics.tailParses).toBe(1);
  expect(markdownRenderMetrics.fullParses).toBe(0);
  expect(markdownRenderMetrics.blockRenders).toBe(0);
  expect(markdownRenderMetrics.parsedCharacters).toBe(
    "streaming tail continued".length,
  );
  expect(markdownWorkMetrics.resumedCharacters).toBe(0);
  expect(host!.querySelector(".assistant-markdown p")).toBe(firstParagraph);
  expect(host!.querySelector(".assistant-markdown pre")).toBe(codeBlock);
  expect(host!.querySelector(".markdown-table")).toBe(tableView);

  resetMarkdownRenderMetrics();
  resetMarkdownWorkMetrics();
  await render(`${text} continued.\n\nA freshly completed sentence.`);
  await vi.waitFor(() =>
    expect(host!.textContent).toContain("A freshly completed sentence."),
  );
  expect(markdownRenderMetrics.blockRenders).toBe(1);
  expect(markdownRenderMetrics.tailParses).toBe(1);
  expect(markdownWorkMetrics.resumedCharacters).toBe(0);
  expect(markdownRenderMetrics.parsedCharacters).toBe(
    "A freshly completed sentence.".length + "streaming tail continued.".length,
  );

  const streamed = host!.querySelector(".assistant-markdown")!;
  const streamedText = streamed.textContent;
  const shape = (node: Element) =>
    ["p", "pre", "table", "h1", "h2", "ul", "ol", "li"].map(
      (selector) => node.querySelectorAll(selector).length,
    );
  const streamedShape = shape(streamed);
  await renderSettled(`${text} continued.\n\nA freshly completed sentence.`);
  await vi.waitFor(() =>
    expect(host!.querySelector(".assistant-markdown")?.textContent).toContain(
      "A freshly completed sentence.",
    ),
  );
  const settled = host!.querySelector(".assistant-markdown")!;
  expect(settled.textContent!.replace(/\s+/g, "")).toBe(
    streamedText!.replace(/\s+/g, ""),
  );
  expect(shape(settled)).toEqual(streamedShape);
  expect(settled.querySelector(".assistant-code-header button")).toBeTruthy();
});

test("an unfinished reference definition on the last line renders the whole body", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const text = "see [x]\n\n[x]: https://example.com";
  await render(text);
  await vi.waitFor(() =>
    expect(
      host!.querySelector('a[href^="https://example.com"]'),
    ).not.toBeNull(),
  );
  expect(host!.textContent).toContain("see x");
  const referenceHost = document.body.appendChild(
    document.createElement("div"),
  );
  let referenceRoot: RenderResult | undefined;
  (referenceRoot = await renderReact(<MarkdownView content={text} generating />, { container: referenceHost! }));
  expect(
    referenceHost.querySelector('a[href^="https://example.com"]'),
  ).not.toBeNull();
  await referenceRoot?.unmount();
  referenceHost.remove();
});

test("a long committed body keeps per-append parse work at the active tail", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const paragraphs = Array.from(
    { length: 120 },
    (_, index) => `Paragraph ${index} with ordinary words.`,
  ).join("\n\n");
  const body = `${paragraphs}\n\n`;
  let tail = "tail";
  const renderText = async () => await render(`${body}${tail}`);
  await renderText();
  const viewport = host.querySelector<HTMLElement>(
    ".assistant-thread__viewport",
  )!;
  host.style.height = "400px";
  host.querySelector<HTMLElement>(".assistant-thread")!.style.height = "400px";
  viewport.style.height = "300px";
  viewport.style.overflow = "auto";
  await vi.waitFor(() => expect(host!.textContent).toContain("tail"), {
    timeout: 15_000,
  });
  await vi.waitFor(() =>
    expect(host!.querySelector("[data-markdown-waiting]")).toBeNull(),
  );
  await new Promise<void>((resolve) =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve())),
  );
  const perAppend: number[] = [];
  for (let step = 0; step < 20; step += 1) {
    tail += ` extra${step}`;
    resetMarkdownRenderMetrics();
    resetMarkdownWorkMetrics();
    await renderText();
    await vi.waitFor(() => expect(host!.textContent).toContain(tail));

    expect(markdownRenderMetrics.tailParses).toBe(1);
    expect(markdownRenderMetrics.fullParses).toBe(0);
    expect(markdownRenderMetrics.blockRenders).toBe(0);
    expect(markdownRenderMetrics.parsedCharacters).toBe(tail.length);
    expect(markdownWorkMetrics.resumedCharacters).toBe(0);
    perAppend.push(markdownRenderMetrics.parsedCharacters);
  }
  expect(perAppend[0]).toBe("tail extra0".length);
  expect(perAppend.at(-1)).toBe(tail.length);
  expect(perAppend.every((value) => value <= tail.length)).toBe(true);
});

test("CDATA HTML blocks render the whole body", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const text = "a\n\n<![CDATA[\nx\n\ny\n]]>\n\nb";
  await render(text);
  await vi.waitFor(() => expect(host!.textContent).toContain("]]>"));
  const referenceHost = document.body.appendChild(
    document.createElement("div"),
  );
  let referenceRoot: RenderResult | undefined;
  (referenceRoot = await renderReact(<MarkdownView content={text} generating />, { container: referenceHost! }));
  const streamedText = host!
    .querySelector(".assistant-markdown")!
    .textContent!.replace(/\s+/g, "");
  expect(streamedText).toBe(referenceHost.textContent!.replace(/\s+/g, ""));
  await referenceRoot?.unmount();
  referenceHost.remove();
});

test("unchanged blocks keep DOM identity when earlier content changes", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  await render("A\n\nB\n\nC\n\ntail");
  await vi.waitFor(() => expect(host!.textContent).toContain("tail"), {
    timeout: 15_000,
  });
  const initial = host!.querySelectorAll<HTMLElement>(".assistant-markdown p");
  expect(initial).toHaveLength(4);
  const second = initial[1];
  const third = initial[2];
  await render("A2\n\nB\n\nC\n\ntail");
  await vi.waitFor(() => expect(host!.textContent).toContain("A2"));
  const replaced = host!.querySelectorAll<HTMLElement>(".assistant-markdown p");
  expect(replaced[1]).toBe(second);
  expect(replaced[2]).toBe(third);
  await render("A2\n\nB\n\nC\n\nD\n\ntail");
  await vi.waitFor(() => expect(host!.textContent).toContain("D"));
  const grown = host!.querySelectorAll<HTMLElement>(".assistant-markdown p");
  expect(grown[1]).toBe(second);
  expect(grown[2]).toBe(third);
});

test("a bare type-1 HTML start tag at line end renders the whole body", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const text = "intro\n\n<script\n\nfoo";
  await render(text);
  await vi.waitFor(() => expect(host!.textContent).toContain("foo"));
  const streamedText = host!
    .querySelector(".assistant-markdown")!
    .textContent!.replace(/\s+/g, "");
  const referenceHost = document.body.appendChild(
    document.createElement("div"),
  );
  let referenceRoot: RenderResult | undefined;
  (referenceRoot = await renderReact(<MarkdownView content={text} generating />, { container: referenceHost! }));
  expect(streamedText).toBe(referenceHost.textContent!.replace(/\s+/g, ""));
  await referenceRoot?.unmount();
  referenceHost.remove();
});

test("early replacement and fallback keep reading position and whole copy", async () => {
  mockMarkdownIPC();
  const copied = vi.spyOn(navigator.clipboard, "writeText").mockResolvedValue();
  host = document.body.appendChild(document.createElement("div"));

  host.style.height = "320px";
  const paragraphs = Array.from({ length: 80 }, (_, index) =>
    index === 3 ? "see [x]" : `P${index} paragraph text`,
  ).join("\n\n");
  const text = `${paragraphs}\n\ntail`;
  await render(text);
  await vi.waitFor(() => expect(host!.textContent).toContain("tail"), {
    timeout: 15_000,
  });
  const viewport = host!.querySelector<HTMLElement>(
    ".assistant-thread__viewport",
  )!;
  host!.querySelector<HTMLElement>(".assistant-thread")!.style.height = "320px";
  viewport.style.height = "320px";
  await vi.waitFor(() =>
    expect(viewport.scrollHeight).toBeGreaterThan(viewport.clientHeight),
  );
  viewport.scrollTop = 40;
  viewport.dispatchEvent(new Event("scroll"));
  await new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)));
  const before = viewport.scrollTop;
  const replaced = text.replace("P0 paragraph text", "P0 changed text");
  await render(replaced);
  await vi.waitFor(() =>
    expect(host!.textContent).toContain("P0 changed text"),
  );
  expect(Math.abs(viewport.scrollTop - before)).toBeLessThanOrEqual(1);
  const fallback = `${replaced}\n\n[x]: https://example.com`;
  await render(fallback);
  await vi.waitFor(() =>
    expect(
      host!.querySelector('a[href^="https://example.com"]'),
    ).not.toBeNull(),
  );
  expect(Math.abs(viewport.scrollTop - before)).toBeLessThanOrEqual(1);
  const terminal: AgentTurn = {
    ...turn,
    phase: "terminal",
    status: "completed",
    outcome: "completed",
    finishedAtMs: 2_000,
  };
  (await renderReact(<AssistantThread
        {...assistantThreadFixtureProps({
          sessionId: "session",
          events: [event(fallback, "complete")],
          isRunning: false,
          turn: terminal,
        })}
      />, { container: host! }));
  const copyButton = await vi.waitFor(() => {
    const element = host!.querySelector<HTMLButtonElement>(
      ".assistant-message__copy",
    );
    expect(element).not.toBeNull();
    return element!;
  });
  copyButton.click();
  await vi.waitFor(() => expect(copied).toHaveBeenCalled());
  expect(copied.mock.calls.at(-1)?.[0]).toBe(fallback);
});

function directView(text: string, scope: object, width = 600) {
  return (
    <ChatRenderCacheProvider scope={scope}>
      <div
        className="assistant-thread__viewport"
        style={{ height: 300, width, overflow: "auto" }}
      >
        <WorkerMarkdownBody
          text={text}
          identity={fixtureContentToken(scope, text)}
          components={markdownComponents}
        />
      </div>
    </ChatRenderCacheProvider>
  );
}
test("a cancelled cold body cannot replace the new scope or new content", async () => {
  host = document.body.appendChild(document.createElement("div"));

  (await renderReact(directView("`" + "a".repeat(199999), {}), { container: host! }));
  await vi.waitFor(() =>
    expect(host!.querySelector("[data-markdown-waiting]")).not.toBeNull(),
  );
  (await renderReact(directView("**current scope**", {}), { container: host! }));
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("current scope"),
  );
  expect(host.querySelector("code")).toBeNull();
  await vi.waitFor(() => expect(host!.querySelector("strong")?.textContent).toBe("current scope"));
});
test("a completed retained body is immediately readable on remount and width change does not parse", async () => {
  host = document.body.appendChild(document.createElement("div"));

  const scope = {},
    text = "**retained** and `code`";
  resetMarkdownRenderMetrics();
  (await renderReact(directView(text, scope), { container: host! }));
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("retained"),
  );
  const count = markdownRenderMetrics.parseCalls;
  (await renderReact(null, { container: host! }));
  (await renderReact(directView(text, scope, 450), { container: host! }));
  expect(host.querySelector("strong")?.textContent).toBe("retained");
  expect(markdownRenderMetrics.parseCalls).toBe(count);
  (await renderReact(directView(text, scope, 350), { container: host! }));
  expect(markdownRenderMetrics.parseCalls).toBe(count);
  (await renderReact(directView(text, {}), { container: host! }));
  expect(host.querySelector("strong")).toBeNull();
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("retained"),
  );
  expect(markdownRenderMetrics.parseCalls).toBe(count + 1);
});
test("offscreen graphics tables and images remain unmaterialized until their existing viewport reaches them", async () => {
  host = document.body.appendChild(document.createElement("div"));

  const text =
    Array.from(
      { length: 60 },
      (_, i) => `Visible paragraph ${i} with ordinary text.`,
    ).join("\n\n") +
    "\n\n```mermaid\nflowchart LR\nA-->B\n```\n\n| a | b |\n| - | - |\n| 1 | 2 |\n\n![image](https://example.invalid/image.png)";
  resetMarkdownRenderMetrics();
  (await renderReact(directView(text, {}), { container: host! }));
  await vi.waitFor(() =>
    expect(host!.querySelector("p")?.textContent).toContain(
      "Visible paragraph",
    ),
  );
  expect(host.querySelector(".mermaid-diagram")).toBeNull();
  expect(host.querySelector(".markdown-table")).toBeNull();
  expect(host.querySelector("img")).toBeNull();
  expect(host.querySelectorAll("p").length).toBeLessThanOrEqual(20);
  expect(markdownViewMetrics.materialized).toBeGreaterThan(0);
  const viewport = host.querySelector<HTMLElement>(
    ".assistant-thread__viewport",
  )!;
  viewport.scrollTop = viewport.scrollHeight;
  viewport.dispatchEvent(new Event("scroll"));
  await vi.waitFor(
    () => expect(host!.querySelector(".mermaid-diagram")).not.toBeNull(),
    { timeout: 10_000 },
  );
  await vi.waitFor(() =>
    expect(host!.querySelector(".markdown-table")).not.toBeNull(),
  );
  expect(host.querySelector("img")?.getAttribute("loading")).toBe("lazy");
}, 20_000);

test("readable streaming text keeps its line breaks and survives completion without a preparation notice", async () => {
  const stylesheet = document.head.appendChild(document.createElement("style"));
  stylesheet.textContent = appStyles;
  onTestFinished(() => stylesheet.remove());
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const intro = "## **已读正文**";
  const prefix = "当助手持续输出同一段回复时，浏览器可能会重新";
  const appended = prefix + "计";
  const tail = () => host!.querySelector<HTMLParagraphElement>(".assistant-markdown p")!;
  const layout = () => {
    const paragraph = tail();
    paragraph.style.cssText = "width: 310px; font: 14px/1.65 system-ui";
    const range = document.createRange();
    range.setStart(paragraph.firstChild!, 0);
    range.setEnd(paragraph.firstChild!, prefix.length);
    const { x, y } = paragraph.getBoundingClientRect();
    return {
      lines: Array.from(range.getClientRects(), rect => [rect.x - x, rect.y - y]),
      wraps: [paragraph, host!.querySelector("h2")!].map(element => getComputedStyle(element).textWrapStyle),
    };
  };
  await render(`${intro}\n\n${prefix}`);
  await vi.waitFor(() => expect(host!.querySelector("strong")?.textContent).toBe("已读正文"));
  await vi.waitFor(() => expect(tail()?.textContent).toBe(prefix));
  const initial = layout();
  const heading = host.querySelector("h2");
  await render(`${intro}\n\n${appended}`);
  expect(host.querySelector("strong")?.textContent).toBe("已读正文");
  expect(host.querySelector("[data-markdown-waiting]")).toBeNull();
  await vi.waitFor(() => expect(tail()?.textContent).toBe(appended));
  expect(layout()).toEqual(initial);
  await renderSettled(`${intro}\n\n${appended}`);
  await vi.waitFor(() => expect(tail()?.closest(".assistant-markdown")?.getAttribute("data-status")).toBeNull());
  expect(host.querySelector("[data-markdown-waiting]")).toBeNull();
  expect(host.querySelector("h2")).toBe(heading);
  expect(tail().textContent).toBe(appended);
  expect(layout()).toEqual(initial);
  expect(initial.wraps).toEqual(["auto", "auto"]);
});

test("a completed body leaves no empty preparation line before subsequent activity", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  await renderSettled("已完成正文");
  await vi.waitFor(() => expect(host!.querySelector("p")?.textContent).toBe("已完成正文"));
  await vi.waitFor(() => expect(host!.querySelector("[data-markdown-waiting]")).toBeNull());
  const slot = host.querySelector<HTMLElement>("[data-markdown-preparation-slot]");
  expect(slot?.getBoundingClientRect().height ?? 0).toBe(0);
});

test("completed text stays mounted while a later Part streams", async () => {
  mockMarkdownIPC();
  host = document.body.appendChild(document.createElement("div"));

  const completed = event("**已经完成**", "complete").parts[0]!;
  const update = async (text: string) => {
    const next = event(text);
    next.parts = [completed, { ...next.parts[0]!, id: "later-part" }];
    (await renderReact(<AssistantThread {...assistantThreadFixtureProps({
      sessionId: "session", events: [next], isRunning: true, turn,
    })} />, { container: host! }));
  };
  await update("后续输出");
  await vi.waitFor(() => expect(host!.textContent).toContain("后续输出"));
  await vi.waitFor(() => expect(host!.querySelector("[data-markdown-waiting]")).toBeNull());
  const completedNode = host.querySelector("strong");
  const notices: string[] = [];
  const observer = new MutationObserver(records => {
    for (const record of records) for (const node of record.addedNodes) {
      if (node instanceof Element && (node.matches("[data-markdown-waiting]") || node.querySelector("[data-markdown-waiting]"))) notices.push(node.textContent ?? "");
    }
  });
  observer.observe(host, { childList: true, subtree: true });
  try {
    for (let index = 1; index <= 3; index++) {
      await update(`后续输出 ${index}`);
      expect(host.querySelector("strong")).toBe(completedNode);
      await vi.waitFor(() => expect(host!.textContent).toContain(`后续输出 ${index}`));
      expect(host.querySelector("strong")).toBe(completedNode);
    }
    expect(notices).toEqual([]);
  } finally { observer.disconnect(); }
});


test("readable content gives feedback for sustained preparation and cancels stale notices", async () => {
  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  onTestFinished(() => { vi.useRealTimers(); });
  host = document.body.appendChild(document.createElement("div"));

  const view = (version?: string) => <MarkdownPreparationProvider>
    <p>已有可读正文</p>
    {version && <MarkdownWaiting deferFor={version} />}
  </MarkdownPreparationProvider>;
  (await renderReact(view("first"), { container: host! }));
  expect(host.querySelector("[data-markdown-waiting]")).toBeNull();
  await act(async () => { await vi.advanceTimersByTimeAsync(150); });
  expect(host.querySelector("[data-markdown-waiting]")).not.toBeNull();
  (await renderReact(view("second"), { container: host! }));
  expect(host.querySelector("[data-markdown-waiting]")).toBeNull();
  (await renderReact(view(), { container: host! }));
  await act(async () => { await vi.advanceTimersByTimeAsync(200); });
  expect(host.querySelector("[data-markdown-waiting]")).toBeNull();
  expect(host.querySelector("[data-markdown-preparation-slot]")).toBeNull();
  expect(host.querySelector("p")?.textContent).toBe("已有可读正文");
});
