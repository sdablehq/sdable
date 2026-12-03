import { act } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { userEvent } from "vitest/browser";
import { cleanup as cleanupReact, render as renderReact } from "vitest-browser-react/pure";
import { MarkdownView } from "./MarkdownView";
import { MermaidDiagram } from "./MermaidDiagram";
import { MermaidRenderError, renderMermaid } from "./mermaidEngine";
import { DefinitionDocumentContent } from "../../features/definition/DefinitionDocumentContent";


let host: HTMLDivElement | undefined;
afterEach(async () => { await cleanupReact();   host = undefined; vi.restoreAllMocks(); });
async function mount(element: React.ReactNode) {
  host = document.body.appendChild(document.createElement("div"));

  await renderReact(element, { container: host! });
}

test("真实引擎绘制七类图并保留各自标签", async () => {
  const diagrams = [
    "flowchart LR\nA[流程甲] --> B[流程乙]",
    "sequenceDiagram\nAlice->>Bob: hello sequence",
    "classDiagram\nclass Vehicle {\n+String name\n}",
    "stateDiagram-v2\n[*] --> Active",
    "erDiagram\nCUSTOMER ||--o{ ORDER : places",
    "gantt\ntitle Work schedule\ndateFormat YYYY-MM-DD\nsection Stage\nTaskOne :a1, 2026-01-01, 1d",
    "pie title Fruit\n\"Apple\" : 10\n\"Pear\" : 5",
  ];
  await mount(<>{diagrams.map(source => <MermaidDiagram key={source} source={source} />)}</>);
  await vi.waitFor(() => expect(host!.querySelectorAll(".mermaid-diagram__viewport svg")).toHaveLength(7), { timeout: 30000 });
  for (const label of ["流程甲", "hello sequence", "Vehicle", "Active", "CUSTOMER", "TaskOne", "Apple"]) expect(host!.textContent).toContain(label);
});

test("文档复制源码，生成与错误恢复局部处理", async () => {
  const source = "flowchart LR\n A[First] --> B[Second]\n";
  const write = vi.spyOn(navigator.clipboard, "writeText").mockRejectedValueOnce(new Error("denied")).mockResolvedValue();
  await mount(<MarkdownView content={`前文\n\n\`\`\`mermaid\n${source}\`\`\`\n\n\`\`\`js\nconst x = 1;\n\`\`\``} />);
  await vi.waitFor(() => expect(host!.querySelector('.mermaid-diagram__viewport svg, [role="alert"]')).not.toBeNull(), { timeout: 10000 });
  expect(host!.querySelector('[role="alert"]')?.textContent).toBeUndefined();
  expect(host!.textContent).toContain("First");
  expect(host!.textContent).toContain("const x = 1;");
  const buttons = host!.querySelectorAll<HTMLButtonElement>(".mermaid-diagram button");
  await userEvent.click(buttons[1]!);
  await vi.waitFor(() => expect(host!.textContent).toContain("复制失败"));
  await userEvent.click(buttons[1]!);
  await vi.waitFor(() => expect(write).toHaveBeenLastCalledWith(source));
  await renderReact(<MermaidDiagram source={"flowchart LR\nA -->"} generating />, { container: host! });
  expect(host!.textContent).toContain("内容生成中");
  expect(host!.querySelector('[role="alert"]')).toBeNull();
  await renderReact(<MermaidDiagram source={"flowchart LR\nA -->"} />, { container: host! });
  await vi.waitFor(() => expect(host!.querySelector('[role="alert"]')).not.toBeNull(), { timeout: 30000 });
  await renderReact(<MermaidDiagram source={"flowchart LR\nA --> B"} />, { container: host! });
  await vi.waitFor(() => expect(host!.querySelector(".mermaid-diagram__viewport svg")).not.toBeNull(), { timeout: 30000 });
});

test("严格模式不执行点击声明或脚本，保留源码", async () => {
  const source = 'flowchart LR\nA --> B\nclick A "https://example.com"';
  await mount(<MermaidDiagram source={source} />);
  await vi.waitFor(() => expect(host!.querySelector('.mermaid-diagram__viewport svg, [role="alert"]')).not.toBeNull(), { timeout: 10000 });
  expect(host!.querySelector('[role="alert"]')?.textContent).toBeUndefined();
  expect(host!.querySelector(".mermaid-diagram__viewport a[href], .mermaid-diagram__viewport script")).toBeNull();
  await userEvent.click(host!.querySelector<HTMLButtonElement>(".mermaid-diagram button")!);
  expect(host!.querySelector(".mermaid-diagram__source")?.textContent).toBe(source);
  const scriptSource = 'flowchart LR\nA["<script>window.mermaidProbe=1</script>"] --> B';
  await renderReact(<MermaidDiagram source={scriptSource} />, { container: host! });
  await vi.waitFor(() => expect(host!.textContent).not.toContain("正在绘图"), { timeout: 10000 });
  expect((window as unknown as Record<string, unknown>).mermaidProbe).toBeUndefined();
  expect(host!.querySelector(".mermaid-diagram__source")?.textContent).toBe(scriptSource);
});

test("引用和列表使用解析后的源码，重新渲染保持源码展开", async () => {
  const content = '> ```mermaid\n> flowchart LR\n> A --> B\n> ```\n\n- Item\n\n  ```mermaid\n  flowchart LR\n  C --> D\n  ```';
  await mount(<MarkdownView content={content} />);
  await vi.waitFor(() => expect(host!.querySelectorAll(".mermaid-diagram__viewport svg")).toHaveLength(2), { timeout: 10000 });
  const diagrams = host!.querySelectorAll(".mermaid-diagram");
  await userEvent.click(diagrams[0]!.querySelector<HTMLButtonElement>("button")!);
  await userEvent.click(diagrams[1]!.querySelector<HTMLButtonElement>("button")!);
  expect(diagrams[0]!.querySelector("pre")?.textContent).toBe("flowchart LR\nA --> B\n");
  expect(diagrams[1]!.querySelector("pre")?.textContent).toBe("flowchart LR\nC --> D\n");
  await renderReact(<MarkdownView content={content} />, { container: host! });
  expect(host!.querySelectorAll(".mermaid-diagram__source")).toHaveLength(2);
  document.documentElement.style.setProperty("--color-text", "#333333");
  await vi.waitFor(() => expect(host!.querySelectorAll(".mermaid-diagram__source")).toHaveLength(2));
  document.documentElement.style.removeProperty("--color-text");
});

test("方案文档保留引用和列表图形源码，同时翻译普通段落", async () => {
  const content = '**WHEN** condition\n\n> ```mermaid\n> flowchart LR\n> A[WHEN] --> B[THEN]\n> ```\n\n- ```mermaid\n  flowchart LR\n  A[WHEN] --> B[THEN]\n  ```\n\n**THEN** result';
  await mount(<DefinitionDocumentContent content={content} locale="zh-CN" />);
  await vi.waitFor(() => expect(host!.querySelectorAll(".mermaid-diagram__viewport svg")).toHaveLength(2), { timeout: 10000 });
  const diagrams = host!.querySelectorAll(".mermaid-diagram");
  for (const diagram of diagrams) {
    expect(diagram.querySelector("svg")?.textContent).toContain("WHEN");
    expect(diagram.querySelector("svg")?.textContent).toContain("THEN");
    await userEvent.click(diagram.querySelector<HTMLButtonElement>("button")!);
    expect(diagram.querySelector("pre")?.textContent).toBe("flowchart LR\nA[WHEN] --> B[THEN]\n");
  }
  expect(host!.querySelectorAll("strong")[0]?.textContent).toBe("当");
  expect(host!.querySelectorAll("strong")[1]?.textContent).toBe("则");
});

test("复制旧源码的迟到结果不提示新源码已复制", async () => {
  let finish!: () => void;
  vi.spyOn(navigator.clipboard, "writeText").mockImplementation(() => new Promise<void>(resolve => { finish = resolve; }));
  await mount(<MermaidDiagram source="flowchart LR\nA --> B" generating />);
  await userEvent.click(host!.querySelectorAll<HTMLButtonElement>("button")[1]!);
  await renderReact(<MermaidDiagram source="flowchart LR\nC --> D" generating />, { container: host! });
  await act(async () => { finish(); });
  expect(host!.textContent).not.toContain("已复制");
});

test("380px 容器中宽实体关系图保持自然宽度并可聚焦滚动", async () => {
  await mount(<div style={{ width: 380 }}><MermaidDiagram source={'erDiagram\n  direction LR\n  CUSTOMER ||--o{ ORDER : contains\n  ORDER ||--o{ ITEM : includes\n  ITEM }o--|| PRODUCT : references\n  PRODUCT }o--|| SUPPLIER : supplied_by'} /></div>);
  await vi.waitFor(() => expect(host!.querySelector(".mermaid-diagram__viewport svg")).not.toBeNull(), { timeout: 10000 });
  const viewport = host!.querySelector<HTMLElement>(".mermaid-diagram__viewport")!;
  expect(viewport.scrollWidth).toBeGreaterThan(viewport.clientWidth);
  viewport.focus();
  expect(document.activeElement).toBe(viewport);
  await userEvent.keyboard("{ArrowRight}");
  await vi.waitFor(() => expect(viewport.scrollLeft).toBeGreaterThan(0));
});

test("引擎错误保留稳定身份和原始异常", async () => {
  const theme = { background: "#ffffff", foreground: "#222222", accent: "#222222", font: "sans-serif", dark: false };
  try {
    await renderMermaid("flowchart LR\nA -->", theme);
    throw new Error("Expected Mermaid to reject invalid source");
  } catch (error) {
    expect(error).toBeInstanceOf(MermaidRenderError);
    expect((error as MermaidRenderError).code).toBe("mermaid_render_failed");
    expect((error as MermaidRenderError).cause).toBeInstanceOf(Error);
  }
});

test("注释与标签中的 URL 是文本，实际图片与样式资源被拒绝且队列恢复", async () => {
  const theme = { background: "#ffffff", foreground: "#222222", accent: "#222222", font: "sans-serif", dark: false };
  for (const source of ['flowchart LR\n%% CSS example url(https://example.com)\nA --> B', 'flowchart LR\nA["url(https://example.com)"] --> B']) {
    expect(await renderMermaid(source, theme)).toContain("<svg");
  }
  await expect(renderMermaid('flowchart LR\nA@{ img: "https://example.com/a.png", label: "image" }', theme)).rejects.toThrow("External images and CSS URLs");
  await expect(renderMermaid('flowchart LR\nA --> B\nstyle A fill:url(https://example.com/a)', theme)).rejects.toThrow("Parse error");
  expect(await renderMermaid('flowchart LR\nA --> B', theme)).toContain("<svg");
});
