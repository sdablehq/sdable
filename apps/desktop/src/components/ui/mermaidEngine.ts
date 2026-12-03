export type MermaidTheme = { background: string; foreground: string; accent: string; font: string; dark: boolean };

export class MermaidRenderError extends Error {
  readonly code = "mermaid_render_failed";
  constructor(cause: unknown) {
    super(cause instanceof Error ? cause.message : String(cause), { cause });
    this.name = "MermaidRenderError";
  }
}

let queue: Promise<void> = Promise.resolve();
let sequence = 0;

function rejectExternalResources(value: unknown, field = ""): void {
  if (typeof value === "string") {
    if ((field === "img" && value) || (/^(?:style|styles|textStyles|cssStyles)$/i.test(field) && /url\s*\(\s*["']?\s*(?:https?:|\/\/|data:)/i.test(value))) {
      throw new Error("External images and CSS URLs are not supported in diagrams");
    }
    return;
  }
  if (value instanceof Map) { for (const item of value.values()) rejectExternalResources(item, field); return; }
  if (Array.isArray(value)) { for (const item of value) rejectExternalResources(item, field); return; }
  if (value && typeof value === "object") for (const [key, item] of Object.entries(value)) rejectExternalResources(item, key);
}

export function renderMermaid(source: string, theme: MermaidTheme): Promise<string> {
  const result = queue.then(async () => {
    const mermaid = (await import("mermaid")).default;
    const id = `sdable-mermaid-${++sequence}`;
    mermaid.initialize({
      startOnLoad: false,
      securityLevel: "strict",
      htmlLabels: false,
      suppressErrorRendering: true,
      secure: ["secure", "securityLevel", "startOnLoad", "suppressErrorRendering", "theme", "themeVariables", "themeCSS", "fontFamily", "altFontFamily", "flowchart", "htmlLabels"],
      theme: "base",
      themeVariables: {
        darkMode: theme.dark, background: theme.background, primaryColor: theme.background,
        primaryTextColor: theme.foreground, primaryBorderColor: theme.foreground,
        lineColor: theme.foreground, textColor: theme.foreground, mainBkg: theme.background,
        secondaryColor: theme.background, tertiaryColor: theme.background,
        fontFamily: theme.font, actorBkg: theme.background, actorTextColor: theme.foreground,
        actorBorder: theme.foreground, signalColor: theme.foreground, signalTextColor: theme.foreground,
      },
      flowchart: { useMaxWidth: false },
      sequence: { useMaxWidth: false },
      gantt: { useMaxWidth: false },
    });
    try {
      const type = mermaid.detectType(source);
      if (!new Set(["flowchart", "flowchart-v2", "sequence", "class", "classDiagram", "state", "stateDiagram", "er", "gantt", "pie"]).has(type)) {
        throw new Error(`Unsupported diagram type: ${type}`);
      }
      const diagram = await mermaid.mermaidAPI.getDiagramFromText(source);
      const db = diagram.db as typeof diagram.db & { getData?: () => unknown };
      rejectExternalResources(db.getData?.());
      rejectExternalResources(diagram.renderer.getClasses?.(source, diagram));
      const { svg } = await mermaid.render(id, source);
      const xml = /xmlns:xlink=/.test(svg) ? svg : svg.replace("<svg", '<svg xmlns:xlink="http://www.w3.org/1999/xlink"');
      const document = new DOMParser().parseFromString(xml, "image/svg+xml");
      const root = document.documentElement;
      if (root.localName !== "svg" || document.querySelector("parsererror")) throw new Error(`Invalid SVG returned by Mermaid: ${document.querySelector("parsererror")?.textContent ?? "missing root"}`);
      const viewBox = root.getAttribute("viewBox")?.trim().split(/[ ,]+/).map(Number);
      if (viewBox?.length === 4 && Number.isFinite(viewBox[2]) && viewBox[2]! > 0) {
        root.setAttribute("width", String(viewBox[2]));
        root.removeAttribute("height");
        root.style.removeProperty("max-width");
      }
      root.querySelectorAll("script, foreignObject, iframe, image, use").forEach(node => node.remove());
      for (const element of [root, ...root.querySelectorAll("*")]) {
        for (const attribute of [...element.attributes]) {
          if (/^on/i.test(attribute.name) || /^(href|xlink:href|src)$/i.test(attribute.name)) element.removeAttribute(attribute.name);
        }
      }
      return new XMLSerializer().serializeToString(root);
    } finally {
      document.getElementById(id)?.remove();
      document.getElementById(`d${id}`)?.remove();
    }
  });
  const wrapped = result.catch((cause: unknown) => { throw new MermaidRenderError(cause); });
  queue = wrapped.then(() => undefined, () => undefined);
  return wrapped;
}
