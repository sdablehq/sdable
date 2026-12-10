import { useEffect, useRef, useState } from "react";
import type { Terminal } from "@xterm/xterm";
import type { FitAddon } from "@xterm/addon-fit";
import type { SearchAddon } from "@xterm/addon-search";
import { nextTerminalWrite } from "./terminalTextSync";
import "@xterm/xterm/css/xterm.css";
import "./TerminalView.scss";

export type TerminalSource =
  | { readonly mode: "snapshot"; readonly id: string; readonly text: string }
  | { readonly mode: "live"; readonly id: string; readonly initialText: string; readonly subscribe: (onChunk: (text: string) => void) => () => void };

type Engine = { terminal: Terminal; fit: FitAddon; search: SearchAddon };

function readTheme() {
  const style = getComputedStyle(document.documentElement);
  const value = (name: string) => style.getPropertyValue(name).trim();
  return {
    background: value("--color-surface-muted") || "#1f2328",
    foreground: value("--color-text") || "#f0f0f0",
    cursor: value("--color-text-muted") || "#bdbdbd",
    selection: value("--color-focus") || "#59616b",
    font: value("--font-family-mono") || "monospace",
  };
}

export function TerminalView({ source, follow = true, search = "", compact = false, label }: {
  source: TerminalSource; follow?: boolean; search?: string; compact?: boolean; label: string;
}) {
  const host = useRef<HTMLDivElement>(null);
  const engine = useRef<Engine | null>(null);
  const written = useRef("");
  const followRef = useRef(follow);
  const [ready, setReady] = useState(false);
  const streamText = source.mode === "live" ? source.initialText : source.text;
  const subscribe = source.mode === "live" ? source.subscribe : null;
  followRef.current = follow;

  useEffect(() => {
    const element = host.current;
    if (!element) return;
    let disposed = false;
    let release: (() => void) | undefined;
    const colors = readTheme();
    void Promise.all([import("@xterm/xterm"), import("@xterm/addon-fit"), import("@xterm/addon-search")]).then(([{ Terminal }, { FitAddon }, { SearchAddon }]) => {
      if (disposed) return;
      const terminal = new Terminal({
        disableStdin: true, convertEol: true, cursorBlink: false, scrollback: 10000,
        fontFamily: colors.font, fontSize: compact ? 11 : 12,
        theme: { background: colors.background, foreground: colors.foreground, cursor: colors.cursor, selectionBackground: colors.selection },
      });
      const fit = new FitAddon();
      const searchAddon = new SearchAddon();
      terminal.loadAddon(fit);
      terminal.loadAddon(searchAddon);
      terminal.open(element);
      const resize = () => { if (element.clientWidth > 0 && element.clientHeight > 0) fit.fit(); };
      resize();
      const observer = new ResizeObserver(resize);
      observer.observe(element);
      const themeObserver = new MutationObserver(() => {
        const next = readTheme();
        terminal.options.theme = { background: next.background, foreground: next.foreground, cursor: next.cursor, selectionBackground: next.selection };
      });
      themeObserver.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme", "class"] });
      engine.current = { terminal, fit, search: searchAddon };
      written.current = "";
      setReady(true);
      release = () => { observer.disconnect(); themeObserver.disconnect(); terminal.dispose(); };
    });
    return () => {
      disposed = true;
      release?.();
      engine.current = null;
      written.current = "";
      setReady(false);
    };
  }, [source.id, compact]);

  useEffect(() => {
    const current = engine.current;
    if (!ready || !current) return;
    const write = nextTerminalWrite(written.current, streamText);
    if (write.kind === "none") return;
    if (write.kind === "reset") current.terminal.reset();
    current.terminal.write(write.text);
    written.current = streamText;
    if (followRef.current) current.terminal.scrollToBottom();
  }, [ready, streamText]);

  useEffect(() => {
    if (!ready || !subscribe) return;
    return subscribe(chunk => {
      const current = engine.current;
      if (!current) return;
      current.terminal.write(chunk);
      written.current += chunk;
      if (followRef.current) current.terminal.scrollToBottom();
    });
  }, [ready, subscribe, source.id]);

  useEffect(() => {
    const current = engine.current;
    if (!ready || !current) return;
    if (!search) { current.search.clearDecorations(); return; }
    current.search.findNext(search, { incremental: true });
  }, [ready, search]);

  useEffect(() => {
    if (follow && ready) engine.current?.terminal.scrollToBottom();
  }, [follow, ready]);

  return <div ref={host} className="terminal-view" role="region" aria-label={label} data-terminal-mode={source.mode} />;
}
