import { useEffect, useId, useMemo, useState } from "react";
import { useLocale } from "../../i18n";
import { copyText } from "../../lib/clipboard";
import { ActionButton } from "./ActionButton";
import { renderMermaid, type MermaidTheme, type MermaidRenderError } from "./mermaidEngine";
import { useChatRenderCache, useChatRenderObservation } from "./chatRenderCache";
import "./mermaid.scss";

function readTheme(): MermaidTheme {
  const root = document.documentElement;
  const style = getComputedStyle(root);
  return {
    background: style.getPropertyValue("--color-surface").trim() || "#ffffff",
    foreground: style.getPropertyValue("--color-text").trim() || "#1f2328",
    accent: style.getPropertyValue("--color-focus").trim() || "#1f2328",
    font: style.getPropertyValue("--font-family-content").trim() || "sans-serif",
    dark: root.dataset.theme === "dark",
  };
}

function useDiagramTheme() {
  const [theme, setTheme] = useState(readTheme);
  useEffect(() => {
    const observer = new MutationObserver(() => {
      const next = readTheme();
      setTheme(previous => JSON.stringify(previous) === JSON.stringify(next) ? previous : next);
    });
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ["style", "data-theme", "class"] });
    return () => observer.disconnect();
  }, []);
  return theme;
}

type Result = { key: string; svg?: string; error?: MermaidRenderError };
export function MermaidDiagram({ source, generating = false }: { source: string; generating?: boolean }) {
  const cache = useChatRenderCache();
  const instance = useId().replace(/[^a-zA-Z0-9_-]/g, "_");
  const { locale } = useLocale();
  const zh = locale === "zh-CN";
  const theme = useDiagramTheme();
  const [showSource, setShowSource] = useState(false);
  const [copyState, setCopyState] = useState<{ source: string; status: "copied" | "failed" } | null>(null);
  const [attempt, setAttempt] = useState(0);
  const [result, setResult] = useState<Result | null>(null);
  const key = useMemo(() => JSON.stringify([source, theme, attempt]), [source, theme, attempt]);
  const cacheKey = useMemo(() => JSON.stringify(["mermaid", source, theme]), [source, theme]);
  const restored = useMemo<Result | null>(() => {
    const svg = cache?.get<string>(cacheKey);
    return svg === undefined ? null : { key, svg: uniqueSvg(svg, instance) };
  }, [cache, cacheKey, key, instance]);
  useEffect(() => {
    if (generating || restored) return;
    let current = true;
    void renderMermaid(source, theme).then(
      svg => { if (current) { cache?.set(cacheKey, svg, 2 * (cacheKey.length + svg.length)); setResult({ key, svg: uniqueSvg(svg, instance) }); } },
      (error: MermaidRenderError) => { if (current) setResult({ key, error }); },
    );
    return () => { current = false; };
  }, [source, theme, generating, key, cacheKey, cache, instance, restored]);
  const visible = generating ? null : result?.key === key ? result : restored;
  useChatRenderObservation(!showSource && visible?.svg ? cacheKey : null);
  const copyStatus = copyState?.source === source ? copyState.status : null;
  async function copy() {
    try { await copyText(source); setCopyState({ source, status: "copied" }); }
    catch { setCopyState({ source, status: "failed" }); }
  }
  return <section className="mermaid-diagram" aria-label={zh ? "Mermaid 图形" : "Mermaid diagram"}>
    <div className="mermaid-diagram__actions">
      <ActionButton purpose="assist" type="button" onClick={() => setShowSource(!showSource)}>{showSource ? (zh ? "查看图形" : "View diagram") : (zh ? "查看源码" : "View source")}</ActionButton>
      <ActionButton purpose="assist" type="button" onClick={() => void copy()}>{zh ? "复制源码" : "Copy source"}</ActionButton>
      {visible?.error && <ActionButton purpose="assist" type="button" onClick={() => setAttempt(value => value + 1)}>{zh ? "重新绘图" : "Retry drawing"}</ActionButton>}
      {copyStatus && <span role="status">{copyStatus === "copied" ? (zh ? "已复制" : "Copied") : (zh ? "复制失败，请重试" : "Copy failed; try again")}</span>}
    </div>
    {generating && <p role="status">{zh ? "内容生成中，等待绘图…" : "Generating content; waiting to draw…"}</p>}
    {!generating && !visible && <p role="status">{zh ? "正在绘图…" : "Drawing…"}</p>}
    {visible?.error && <div role="alert"><p>{zh ? "图形无法绘制：" : "Unable to draw diagram: "}{visible.error.message}</p></div>}
    {(showSource || visible?.error) && <pre className="mermaid-diagram__source" tabIndex={0}><code>{source}</code></pre>}
    {!showSource && visible?.svg && <div className="mermaid-diagram__viewport" tabIndex={0} role="region" aria-label={zh ? "图形滚动区域" : "Scrollable diagram"} dangerouslySetInnerHTML={{ __html: visible.svg }} />}
  </section>;
}

function uniqueSvg(svg: string, instance: string): string {
  const doc = new DOMParser().parseFromString(svg, "image/svg+xml");
  const ids = new Map([...doc.querySelectorAll("[id]")].map(node => [node.id, `${instance}_${node.id}`]));
  const references = (value: string) => value.replace(/url\(\s*#([^\s)]+)\s*\)/g, (match, id: string) => ids.has(id) ? `url(#${ids.get(id)})` : match);
  for (const node of [doc.documentElement, ...doc.querySelectorAll("*")]) {
    for (const attribute of [...node.attributes]) {
      const value = attribute.name === "id" ? ids.get(attribute.value) ?? attribute.value : references(attribute.value);
      if (value !== attribute.value) node.setAttribute(attribute.name, value);
    }
    if (node.localName === "style" && node.textContent) {
      const pattern = /#([a-zA-Z_][\w:.-]*)/g;
      node.textContent = node.textContent.replace(pattern, (match, id: string) => ids.has(id) ? `#${ids.get(id)}` : match);
    }
  }
  return new XMLSerializer().serializeToString(doc.documentElement);
}
