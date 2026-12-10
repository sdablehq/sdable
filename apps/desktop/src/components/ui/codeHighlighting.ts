import type { HighlighterCore } from "shiki/core";

export type CodeTheme = "light" | "dark";

export type HighlightedLine = readonly { readonly content: string; readonly color: string | undefined }[];

export type HighlightedCode = {
  readonly foreground: string | undefined;
  readonly background: string | undefined;
  readonly lines: readonly HighlightedLine[];
};

const languageLoaders = {
  bash: () => import("@shikijs/langs/bash"),
  c: () => import("@shikijs/langs/c"),
  csharp: () => import("@shikijs/langs/csharp"),
  css: () => import("@shikijs/langs/css"),
  diff: () => import("@shikijs/langs/diff"),
  go: () => import("@shikijs/langs/go"),
  html: () => import("@shikijs/langs/html"),
  ini: () => import("@shikijs/langs/ini"),
  java: () => import("@shikijs/langs/java"),
  javascript: () => import("@shikijs/langs/javascript"),
  json: () => import("@shikijs/langs/json"),
  jsonc: () => import("@shikijs/langs/jsonc"),
  jsx: () => import("@shikijs/langs/jsx"),
  kotlin: () => import("@shikijs/langs/kotlin"),
  less: () => import("@shikijs/langs/less"),
  lua: () => import("@shikijs/langs/lua"),
  python: () => import("@shikijs/langs/python"),
  rust: () => import("@shikijs/langs/rust"),
  scss: () => import("@shikijs/langs/scss"),
  sql: () => import("@shikijs/langs/sql"),
  swift: () => import("@shikijs/langs/swift"),
  toml: () => import("@shikijs/langs/toml"),
  tsx: () => import("@shikijs/langs/tsx"),
  typescript: () => import("@shikijs/langs/typescript"),
  xml: () => import("@shikijs/langs/xml"),
  yaml: () => import("@shikijs/langs/yaml"),
} as const;

export type CodeLanguage = keyof typeof languageLoaders;

const languagesByExtension: Readonly<Record<string, CodeLanguage>> = {
  bash: "bash", c: "c", cjs: "javascript", cs: "csharp", css: "css",
  diff: "diff", go: "go", h: "c", htm: "html", html: "html",
  ini: "ini", java: "java", js: "javascript", json: "json", jsonc: "jsonc", jsx: "jsx",
  kt: "kotlin", kts: "kotlin", less: "less", lua: "lua", mjs: "javascript", py: "python",
  rs: "rust", scss: "scss", sh: "bash", sql: "sql", swift: "swift", toml: "toml",
  ts: "typescript", tsx: "tsx", xml: "xml", yaml: "yaml", yml: "yaml", zsh: "bash",
};

export function codeLanguageForPath(path: string | undefined): CodeLanguage | null {
  const name = path?.split("/").pop() ?? "";
  const extension = name.includes(".") ? name.slice(name.lastIndexOf(".") + 1).toLowerCase() : "";
  return languagesByExtension[extension] ?? null;
}

export function isCodeLanguage(value: string): value is CodeLanguage {
  return value in languageLoaders;
}

let highlighter: Promise<HighlighterCore> | null = null;
const loadedLanguages = new Set<string>();

function loadHighlighter() {
  highlighter ??= (async () => {
    const [{ createHighlighterCore }, { createOnigurumaEngine }] = await Promise.all([
      import("shiki/core"), import("shiki/engine/oniguruma"),
    ]);
    return createHighlighterCore({
      themes: [import("@shikijs/themes/github-light"), import("@shikijs/themes/github-dark")],
      langs: [],
      engine: createOnigurumaEngine(import("shiki/wasm")),
    });
  })();
  return highlighter;
}

export async function highlightCode(text: string, language: CodeLanguage, theme: CodeTheme): Promise<HighlightedCode> {
  const instance = await loadHighlighter();
  if (!loadedLanguages.has(language)) {
    await instance.loadLanguage(languageLoaders[language]);
    loadedLanguages.add(language);
  }
  const result = instance.codeToTokens(text, { lang: language, theme: theme === "dark" ? "github-dark" : "github-light" });
  return {
    foreground: result.fg,
    background: result.bg,
    lines: result.tokens.map(line => line.map(token => ({ content: token.content, color: token.color }))),
  };
}

export function readCodeTheme(): CodeTheme {
  return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
}

export function observeCodeTheme(onChange: (theme: CodeTheme) => void): () => void {
  const observer = new MutationObserver(() => onChange(readCodeTheme()));
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "class"] });
  return () => observer.disconnect();
}
