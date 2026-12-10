import { useEffect, useRef, useState } from "react";
import { codeLanguageForPath, highlightCode, isCodeLanguage, observeCodeTheme, readCodeTheme, type CodeLanguage, type CodeTheme, type HighlightedCode } from "./codeHighlighting";
import "./CodeView.scss";

type Result = { readonly key: string; readonly code: HighlightedCode };

function CodeLines({ text, startLine, code }: { text: string; startLine: number; code?: HighlightedCode | undefined }) {
  const lines = code?.lines ?? text.split("\n").map(line => [{ content: line, color: undefined }]);
  return <>{lines.map((tokens, index) => {
    const number = startLine + index;
    return <span key={number} className="code-view__line" data-line-number={number}>
      <span className="code-view__number" aria-hidden="true">{number}</span>
      <span className="code-view__text">{tokens.map((token, tokenIndex) =>
        <span key={tokenIndex} style={token.color ? { color: token.color } : undefined}>{token.content}</span>)}</span>
      {"\n"}
    </span>;
  })}</>;
}

export function CodeView({ text, path, startLine = 1, language }: {
  text: string; path?: string | undefined; startLine?: number; language?: string | undefined;
}) {
  const [theme, setTheme] = useState<CodeTheme>(readCodeTheme);
  const [result, setResult] = useState<Result | null>(null);
  const attempt = useRef(0);
  const resolvedLanguage: CodeLanguage | null = language && isCodeLanguage(language) ? language : codeLanguageForPath(path);
  const key = JSON.stringify([text, resolvedLanguage, theme]);
  useEffect(() => observeCodeTheme(setTheme), []);
  useEffect(() => {
    if (!resolvedLanguage) { setResult(null); return; }
    const current = ++attempt.current;
    let active = true;
    void highlightCode(text, resolvedLanguage, theme).then(
      code => { if (active && current === attempt.current) setResult({ key, code }); },
      () => { if (active && current === attempt.current) setResult(null); },
    );
    return () => { active = false; };
  }, [key, text, resolvedLanguage, theme]);
  const code = result?.key === key ? result.code : undefined;
  const background = code?.background;
  return <div className="code-view" data-language={resolvedLanguage ?? undefined}>
    {path && <p className="code-view__path">{path}</p>}
    <div className="code-view__scroll">
      <pre className="code-view__code" style={{ ...(background ? { background } : {}), ...(code?.foreground ? { color: code.foreground } : {}) }} data-start-line={startLine}>
        <CodeLines text={text} startLine={startLine} code={code} />
      </pre>
    </div>
  </div>;
}
