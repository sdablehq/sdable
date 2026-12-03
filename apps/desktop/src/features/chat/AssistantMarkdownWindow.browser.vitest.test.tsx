import { afterEach, expect, test, vi } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { useLayoutEffect } from "react";
import {
  markdownComponents,
  markdownRenderMetrics,
  resetMarkdownRenderMetrics,
} from "./AssistantMarkdown";
import { WorkerMarkdownBody, useMarkdownScan } from "./presentation/markdownView";
import {
  ChatRenderCacheProvider,
  useChatRenderCache,
  type ChatRenderCache,
} from "../../components/ui/chatRenderCache";
import { createProjectStore } from "../../state/project/projectStore";
import {
  createHistorySnapshot,
  publishHistory,
} from "../../state/project/sessionState";
import {
  claimRetainedHistory,
  retainHistoryWindow,
} from "../../state/project/historyRetention";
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
});
function mount() {
  host = document.body.appendChild(document.createElement("div"));

}
function Capture({
  capture,
}: {
  capture?: ((cache: ChatRenderCache) => void) | undefined;
}) {
  const cache = useChatRenderCache();
  useLayoutEffect(() => {
    if (cache) capture?.(cache);
  }, [cache, capture]);
  return null;
}
function Surface({
  text,
  scope,
  capture,
}: {
  text: string;
  scope: object;
  capture?: ((cache: ChatRenderCache) => void) | undefined;
}) {
  return (
    <ChatRenderCacheProvider scope={scope}>
      <Capture capture={capture} />
      <div
        className="assistant-thread__viewport"
        style={{ height: 300, width: 600, overflow: "auto" }}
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
function bottom() {
  const v = host!.querySelector<HTMLElement>(".assistant-thread__viewport")!;
  v.scrollTop = v.scrollHeight;
  v.dispatchEvent(new Event("scroll"));
}
function ScannedProjection({ source, identity }: { source: string; identity: object }) {
  const { artifact, pending } = useMarkdownScan(source, identity);
  return <output>{pending ? "preparing" : artifact?.value.rows.length}</output>;
}
test("retained history counts short-paragraph projection metadata in the render cache budget", async () => {
  mount();
  const project = createProjectStore("markdown-scan-budget");
  const key = JSON.stringify(["s", "adapter", "provider", "workspace"]);
  for (const count of [100, 12000]) {
    const snapshot = { ...createHistorySnapshot(), snapshotGeneration: 1, loadedPages: 1 };
    publishHistory(project, key, () => snapshot);
    await renderReact(<ChatRenderCacheProvider scope={snapshot.presentationScope}>
        <ScannedProjection source={"x\n\n".repeat(count)} identity={snapshot.presentationScope} />
      </ChatRenderCacheProvider>, { container: host! });
    await vi.waitFor(() => expect(host!.querySelector("output")?.textContent).toBe(String(count)), { timeout: 30000 });
    await renderReact(null, { container: host! });
    retainHistoryWindow(project, key);
    expect(claimRetainedHistory(project, key)).toBe(count === 100);
    if (count > 100) expect(project.store.getState().sessions.histories[key]).toBeUndefined();
  }
}, 45000);
test("long lists and tables materialize native visible children and reach their final row", async () => {
  mount();
  for (const table of [false, true]) {
    const source = table
      ? "| Name | Value |\n| - | - |\n" +
        Array.from({ length: 1000 }, (_, i) => `| row${i} | value${i} |`).join(
          "\n",
        )
      : Array.from({ length: 1000 }, (_, i) => `${i + 7}. row${i}`).join("\n");
    await renderReact(<Surface text={source} scope={{}} />, { container: host! });
    const selector = table
      ? "tbody tr:not([data-markdown-spacer])"
      : "ol li:not([data-markdown-spacer])";
    await vi.waitFor(
      () =>
        expect(host!.querySelector(selector)?.textContent).toContain("row0"),
      { timeout: 120000 },
    );
    expect(host!.querySelectorAll(selector).length).toBeLessThan(60);
    if (!table)
      expect(host!.querySelector(selector)?.getAttribute("value")).toBe("7");
    expect(
      host!.querySelector(
        "ul > div,ol > div,tbody > div,tr > div,table > span",
      ),
    ).toBeNull();
    bottom();
    await vi.waitFor(
      () =>
        expect(
          host!.querySelector(selector + ":last-of-type")?.textContent ??
            Array.from(host!.querySelectorAll(selector)).at(-1)?.textContent,
        ).toContain("row999"),
      { timeout: 10000 },
    );
    expect(host!.querySelectorAll(selector).length).toBeLessThan(60);
  }
}, 180000);
test("a language code fence keeps bounded text mounts while scrolling exposes its complete content", async () => {
  mount();
  const source =
    "```javascript\n" +
    Array.from({ length: 5000 }, (_, i) => `line${i}`).join("\n") +
    "\n```";
  await renderReact(<Surface text={source} scope={{}} />, { container: host! });
  await vi.waitFor(
    () => expect(host!.querySelector("code")?.textContent).toContain("line0"),
    { timeout: 30000 },
  );
  expect(host!.querySelector(".assistant-code-header")?.textContent).toContain(
    "javascript",
  );
  expect(host!.querySelector("code")!.textContent!.length).toBeLessThan(10000);
  const measuredFlowFits = () => {
    const window = host!.querySelector<HTMLElement>("code [data-markdown-window]")!;
    const flow = window.firstElementChild!.getBoundingClientRect();
    expect(flow.height).toBeGreaterThan(0);
    expect(window.getBoundingClientRect().bottom).toBeGreaterThanOrEqual(flow.bottom - 1);
  };
  await vi.waitFor(measuredFlowFits);
  bottom();
  await vi.waitFor(
    () =>
      expect(host!.querySelector("code")?.textContent).toContain("line4999"),
    { timeout: 10000 },
  );
  expect(host!.querySelector("code")!.textContent!.length).toBeLessThan(10000);
  await vi.waitFor(measuredFlowFits);
}, 45000);
test("a cold replacement preserves readable content until completion and a new scope clears it", async () => {
  mount();
  const scope = {};
  await renderReact(<Surface text="**readable**" scope={scope} />, { container: host! });
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("readable"),
  );
  await renderReact(null, { container: host! });
  await renderReact(<Surface text="**readable**" scope={scope} />, { container: host! });
  expect(host!.querySelector("strong")?.textContent).toBe("readable");
  await renderReact(<Surface text={"word ".repeat(2000) + "**replacement**"} scope={scope} />, { container: host! });
  expect(host!.querySelector("strong")?.textContent).toBe("readable");
  expect(host!.querySelector("[data-markdown-waiting]")).not.toBeNull();
  await vi.waitFor(
    () => expect(host!.querySelector("[data-markdown-waiting]")).toBeNull(),
    { timeout: 30000 },
  );
  expect(host!.textContent).not.toContain("readable");
  await renderReact(<Surface text="**new scope**" scope={{}} />, { container: host! });
  expect(host!.textContent).not.toContain("replacement");
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("new scope"),
  );
}, 40000);
test("retained history reuses observed rich content and invalidates a window whose rich result exceeds its cache budget", async () => {
  mount();
  const project = createProjectStore("markdown-retention");
  const key = JSON.stringify(["s", "adapter", "provider", "workspace"]);
  const snapshot = {
    ...createHistorySnapshot(),
    snapshotGeneration: 1,
    loadedPages: 1,
  };
  publishHistory(project, key, () => snapshot);
  let cache: ChatRenderCache | undefined;
  const capture = (value: ChatRenderCache) => {
    cache = value;
  };
  resetMarkdownRenderMetrics();
  await renderReact(<Surface
        text="**retained**"
        scope={snapshot.presentationScope}
        capture={capture}
      />, { container: host! });
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("retained"),
  );
  for (let i = 0; i < 140; i++) cache!.set("background:" + i, {}, 32768);
  const parses = markdownRenderMetrics.parseCalls;
  await renderReact(null, { container: host! });
  retainHistoryWindow(project, key);
  expect(claimRetainedHistory(project, key)).toBe(true);
  await renderReact(<Surface text="**retained**" scope={snapshot.presentationScope} />, { container: host! });
  expect(host!.querySelector("strong")?.textContent).toBe("retained");
  expect(markdownRenderMetrics.parseCalls).toBe(parses);
  const large = {
    ...createHistorySnapshot(),
    snapshotGeneration: 2,
    loadedPages: 1,
  };
  publishHistory(project, key, () => large);
  await renderReact(<Surface
        text={"```text\n" + "x".repeat(1_100_000) + "\n```"}
        scope={large.presentationScope}
      />, { container: host! });
  await vi.waitFor(
    () => expect(host!.querySelector("code")?.textContent).toContain("xxx"),
    { timeout: 60000 },
  );
  await renderReact(null, { container: host! });
  retainHistoryWindow(project, key);
  expect(project.store.getState().sessions.histories[key]).toBeUndefined();
  expect(claimRetainedHistory(project, key)).toBe(false);
}, 90000);

test("execution failure preserves readable content and the same diagnostic reaches the existing error view before natural recovery", async () => {
  mount();
  const scope = {};
  await renderReact(<Surface text="**readable**" scope={scope} />, { container: host! });
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("readable"),
  );
  const source = "diagnostic-probe-content",
    original = Worker.prototype.postMessage;
  let failed = false;
  const spy = vi
    .spyOn(Worker.prototype, "postMessage")
    .mockImplementation(function (this: Worker, message: unknown) {
      if (!failed && typeof message === "object" && message !== null && "source" in message && message.source === source) {
        failed = true;
        throw Error("injected Worker transport failure");
      }
      return original.call(this, message);
    });
  try {
    await renderReact(<Surface text={source} scope={scope} />, { container: host! });
    await vi.waitFor(() =>
      expect(host!.querySelector(".error-projection")).not.toBeNull(),
    );
    expect(host!.querySelector("strong")?.textContent).toBe("readable");
    expect(host!.querySelector(".error-projection__code")).not.toBeNull();
    expect(
      host!.querySelector(".error-projection__detail-body")?.textContent,
    ).toContain("assistant-markdown");
    expect(host!.textContent).not.toContain(source);
  } finally {
    spy.mockRestore();
  }
  await renderReact(<Surface text="**recovered**" scope={scope} />, { container: host! });
  await vi.waitFor(() =>
    expect(host!.querySelector("strong")?.textContent).toBe("recovered"),
  );
  expect(host!.querySelector(".error-projection")).toBeNull();
});

test("wide table rows defer horizontal cells while retaining native table structure", async () => {
  mount();
  const names = Array.from({ length: 150 }, (_, i) => "H" + i);
  const source =
    "|" +
    names.join("|") +
    "|\n|" +
    names.map(() => "-").join("|") +
    "|\n|" +
    names.join("|") +
    "|";
  await renderReact(<Surface text={source} scope={{}} />, { container: host! });
  await vi.waitFor(
    () => expect(host!.querySelector("th")?.textContent).toContain("H0"),
    { timeout: 30000 },
  );
  expect(host!.querySelectorAll("th").length).toBeLessThan(40);
  const viewport = host!.querySelector<HTMLElement>(".markdown-table")!;
  viewport.scrollLeft = viewport.scrollWidth;
  viewport.dispatchEvent(new Event("scroll"));
  await vi.waitFor(
    () =>
      expect(
        Array.from(host!.querySelectorAll("th")).at(-1)?.textContent,
      ).toContain("H149"),
    { timeout: 10000 },
  );
  expect(host!.querySelectorAll("th").length).toBeLessThan(40);
  expect(host!.querySelector("tr > span,tr > div")).toBeNull();
}, 45000);

function RetainedBlocks({ text, scope }: { text: string; scope: object }) {
  const { artifact } = useMarkdownScan(text, fixtureContentToken(scope, text));
  const scan = artifact?.value;
  return <>{[...(scan?.rows ?? []), ...(scan?.tail ? [scan.tail] : [])].map(row =>
    <WorkerMarkdownBody key={row.key} text={row.source} identity={row.identity} components={markdownComponents} />
  )}</>;
}
test.each(["remount", "restore cached source"])("same-scope %s then append retains completed block DOM and cached parses", async mode => {
  mount();
  const scope = {}, source = "**first**\n\n**second**\n\ntail";
  const view = (text: string) => <ChatRenderCacheProvider scope={scope}><RetainedBlocks text={text} scope={scope} /></ChatRenderCacheProvider>;
  const rendered = await renderReact(view(source), { container: host! });
  await vi.waitFor(() => expect(host!.querySelectorAll("strong")).toHaveLength(2));
  await vi.waitFor(() => expect(host!.textContent).toContain("tail"));
  if (mode === "remount") await rendered.rerender(<></>);
  else {
    await rendered.rerender(view("**replacement**\n\n**second**\n\ntail"));
    await vi.waitFor(() => expect(host!.textContent).toContain("replacement"));
  }
  await rendered.rerender(view(source));
  await expect.poll(() => Array.from(host!.querySelectorAll("strong"), node => node.textContent)).toEqual(["first", "second"]);
  const before = [...host!.querySelectorAll("strong")];
  const parses = markdownRenderMetrics.parseCalls;
  await rendered.rerender(view(source + " appended"));
  await vi.waitFor(() => expect(host!.textContent).toContain("tail appended"));
  expect(host!.querySelectorAll("strong")[0]).toBe(before[0]);
  expect(host!.querySelectorAll("strong")[1]).toBe(before[1]);
  expect(markdownRenderMetrics.parseCalls).toBe(parses + 1);
});
