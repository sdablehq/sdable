import { afterEach, expect, test } from "vitest";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { MarkdownViewport } from "./markdownViewport";
import { MarkdownFlowViewport } from "./markdownFlowViewport";


let viewport: HTMLDivElement | undefined;
afterEach(async () => {
  await cleanupReact();
  viewport?.remove();

  viewport = undefined;
});
const frames = async () => {
  for (let i = 0; i < 6; i++) await new Promise(requestAnimationFrame);
};

test.each(["paragraphs", "list", "columns"] as const)("mounting and reentering %s preserves the borrowed scroll position", async kind => {
  viewport = document.body.appendChild(document.createElement("div"));
  const horizontal = kind === "columns";
  viewport.className = horizontal ? "markdown-table" : "assistant-thread__viewport";
  viewport.style.cssText = "height:200px;width:500px;overflow:auto;position:relative";
  const before = viewport.appendChild(document.createElement("div"));
  before.style.cssText = horizontal ? "width:4000px;height:1px" : "height:4000px";
  const mount = viewport.appendChild(document.createElement("div"));

  const render = async () => await renderReact(kind === "paragraphs"
    ? <MarkdownViewport count={100} getKey={String} estimate={() => 30} render={i => <p style={{ height: 30, margin: 0 }}>paragraph {i}</p>} />
    : horizontal
      ? <table style={{ borderSpacing: 0 }}><tbody><tr><MarkdownFlowViewport parent="tr" count={100} estimate={() => 100} render={(i, measure) => <td key={i} ref={measure} data-index={i} style={{ minWidth: 100, padding: 0 }}>column {i}</td>} /></tr></tbody></table>
      : <ol><MarkdownFlowViewport parent="ol" count={100} estimate={() => 30} render={(i, measure) => <li key={i} ref={measure} data-index={i} style={{ height: 30 }}>item {i}</li>} /></ol>, { container: mount! });
  for (let entry = 0; entry < 2; entry++) {
    if (horizontal) viewport.scrollLeft = 700;
    else viewport.scrollTop = 900;
    await render();
    await frames();
    expect(horizontal ? viewport.scrollLeft : viewport.scrollTop).toBe(horizontal ? 700 : 900);
    await renderReact(null, { container: mount! });
  }
});
