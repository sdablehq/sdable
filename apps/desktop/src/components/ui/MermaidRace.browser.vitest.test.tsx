import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { act, useLayoutEffect } from "react";
import { MermaidDiagram } from "./MermaidDiagram";
import { ChatRenderCacheProvider } from "./chatRenderCache";

const draws = vi.hoisted(() => [] as { source: string; resolve: (svg: string) => void; reject: (error: Error) => void }[]);
vi.mock("./mermaidEngine", () => ({ renderMermaid: (source: string) => new Promise<string>((resolve, reject) => draws.push({ source, resolve, reject })) }));

let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; draws.length = 0; document.documentElement.style.removeProperty("--color-text"); });

test("旧源码和旧主题的结果不覆盖新内容，源码展开选择保留", async () => {
  host = document.body.appendChild(document.createElement("div"));
  const render = async (source: string) => await renderReact(<MermaidDiagram source={source} />, { container: host! });
  await render("old");
  await vi.waitFor(() => expect(draws.length).toBe(1));
  await render("new");
  await vi.waitFor(() => expect(draws.length).toBe(2));
  draws[0]!.reject(new Error("old failure"));
  draws[1]!.resolve('<svg xmlns="http://www.w3.org/2000/svg"><text>new result</text></svg>');
  await vi.waitFor(() => expect(host!.textContent).toContain("new result"));
  expect(host!.textContent).not.toContain("old failure");
  await userEvent.click(host!.querySelector<HTMLButtonElement>("button")!);
  document.documentElement.style.setProperty("--color-text", "#123456");
  await vi.waitFor(() => expect(draws.length).toBe(3));
  expect(host!.querySelector(".mermaid-diagram__source")?.textContent).toBe("new");
  draws[2]!.resolve('<svg xmlns="http://www.w3.org/2000/svg"><text>themed</text></svg>');
  await vi.waitFor(() => expect(host!.textContent).not.toContain("正在绘图"));
  expect(host!.querySelector(".mermaid-diagram__source")?.textContent).toBe("new");
});

test("旧源码的成功结果晚到时不会替换新图", async () => {
  host = document.body.appendChild(document.createElement("div"));
  const render = async (source: string) => await renderReact(<MermaidDiagram source={source} />, { container: host! });
  await render("old");
  await vi.waitFor(() => expect(draws.length).toBe(1));
  await render("new");
  await vi.waitFor(() => expect(draws.length).toBe(2));
  draws[1]!.resolve('<svg xmlns="http://www.w3.org/2000/svg"><text>current</text></svg>');
  await vi.waitFor(() => expect(host!.textContent).toContain("current"));
  await act(async () => { draws[0]!.resolve('<svg xmlns="http://www.w3.org/2000/svg"><text>obsolete</text></svg>'); });
  expect(host!.textContent).toContain("current");
  expect(host!.textContent).not.toContain("obsolete");
});

test("相同会话重挂载复用图形并隔离 SVG 标识，主题变化重新绘图", async () => {
  host = document.body.appendChild(document.createElement("div"));
  const scope = {};
  const firstCommits: boolean[] = [];
  function View() {
    useLayoutEffect(() => { firstCommits.push(host!.querySelector("svg") !== null); }, []);
    return <ChatRenderCacheProvider scope={scope}><MermaidDiagram source="same" /></ChatRenderCacheProvider>;
  }
  const view = () => <View />;
  await renderReact(view(), { container: host! });
  await vi.waitFor(() => expect(draws.length).toBe(1));
  draws[0]!.resolve('<svg xmlns="http://www.w3.org/2000/svg"><defs><marker id="arrow" /></defs><path marker-end="url(#arrow)"/><text>arrow</text></svg>');
  await vi.waitFor(() => expect(host!.querySelector("marker")).not.toBeNull());
  const first = host!.querySelector("marker")!.id;
  await renderReact(null, { container: host! });
  await renderReact(view(), { container: host! });
  await vi.waitFor(() => expect(host!.querySelector("marker")).not.toBeNull());
  expect(draws.length).toBe(1);
  const marker = host!.querySelector("marker")!.id;
  expect(marker).not.toBe(first);
  expect(host!.querySelector("path")!.getAttribute("marker-end")).toBe(`url(#${marker})`);
  expect(host!.querySelector("text")!.textContent).toBe("arrow");
  expect(firstCommits).toEqual([false, true]);
  document.documentElement.style.setProperty("--color-text", "#123456");
  await vi.waitFor(() => expect(draws.length).toBe(2));
  draws[1]!.resolve('<svg xmlns="http://www.w3.org/2000/svg"><text>new theme</text></svg>');
  await vi.waitFor(() => expect(host!.textContent).toContain("new theme"));
});
