import { Activity, createContext, useContext, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { ConversationIcon } from "../ui/icons";
import "./previewConversation.scss";

type Quote = string | import("../../types/structuredInput").AnnotationBlock;
export type PreviewSubject = { session: string } | { change: string };

// The project owns navigation, permissions and message admission. Preview only
// requests its own conversation; it never renders a previously selected thread.
export type PreviewHost = {
  open: (subject: PreviewSubject, current: () => boolean) => Promise<boolean>;
  matches: (subject: PreviewSubject) => boolean;
  title: string;
  render: (active: boolean) => ReactNode;
  quote: (text: Quote) => void;
};
export const PreviewConversation = createContext<PreviewHost | null>(null);

export function usePreviewConversation(
  subject: PreviewSubject | null,
  zh: boolean,
  label: string,
  active = true,
  beforeOpen?: () => void,
  avatar = false,
) {
  const host = useContext(PreviewConversation);
  const key = active && subject && host ? JSON.stringify(subject) : null;
  const [state, setState] = useState<{ key: string; phase: "hidden" | "loading" | "ready" | "failed" }>();
  const request = useRef(0);
  const trigger = useRef<HTMLButtonElement>(null);
  const phase = state?.key === key ? state.phase : undefined;
  const showing = !!phase && phase !== "hidden";
  const matched = !!(subject && host?.matches(subject));
  const pendingQuote = useRef<Quote[]>([]);
  useLayoutEffect(() => {
    setState(undefined);
    return () => {
      request.current++;
      pendingQuote.current = [];
    };
  }, [key]);
  useLayoutEffect(() => {
    if (host && matched && phase === "ready" && pendingQuote.current.length) {
      const text = pendingQuote.current;
      pendingQuote.current = [];
      text.forEach(item => host.quote(item));
    }
  }, [host, matched, phase]);
  const close = () => {
    request.current++;
    pendingQuote.current = [];
    if (key) setState({ key, phase: "hidden" });
    trigger.current?.focus({ preventScroll: true });
  };
  const open = async (quote?: Quote) => {
    if (!host || !key || !subject) return;
    if (phase === "loading") {
      if (quote) pendingQuote.current.push(quote);
      return;
    }
    if (!showing) beforeOpen?.();
    if (matched && (phase === "ready" || phase === "hidden")) {
      if (phase === "hidden") setState({ key, phase: "ready" });
      if (quote) host.quote(quote);
      return;
    }
    const ticket = ++request.current;
    const current = () => ticket === request.current;
    if (quote) pendingQuote.current = [quote];
    setState({ key, phase: "loading" });
    const ok = await host.open(subject, current).catch(() => false);
    if (current()) setState({ key, phase: ok ? "ready" : "failed" });
  };
  const error = phase === "failed" || (phase === "ready" && !matched);
  const action = showing ? (zh ? "隐藏对话" : "Hide chat") : zh ? "打开对话" : "Open chat";
  const toggle =
    host && active ? (
      <button
        ref={trigger}
        type="button"
        className="preview-talk"
        aria-expanded={showing}
        disabled={!subject}
        aria-label={action + " · " + label}
        title={!subject ? (zh ? "请先关联一个可用会话" : "Link an active conversation first") : action + " · " + label}
        onClick={() => (showing ? close() : void open())}
      >
        {avatar && label.trim() ? (
          <span className="preview-initial" aria-hidden="true">
            {Array.from(label.trim())[0]}
          </span>
        ) : (
          <>
            <ConversationIcon aria-hidden="true" />
            <span>{label}</span>
          </>
        )}
      </button>
    ) : null;
  const pane =
    phase && matched && (phase === "ready" || phase === "hidden") ? (
      <Activity mode={showing ? "visible" : "hidden"}>{host?.render(showing)}</Activity>
    ) : showing ? (
      <div className="preview-conversation-status" role="status">
        {error ? (
          <>
            {zh ? "无法打开关联会话" : "Conversation unavailable"}
            <button type="button" onClick={() => void open()}>
              {zh ? "重试" : "Retry"}
            </button>
          </>
        ) : zh ? (
          "正在打开会话…"
        ) : (
          "Opening conversation…"
        )}
      </div>
    ) : null;
  return {
    toggle,
    open,
    close,
    available: !!key,
    connected: matched && phase === "ready",
    showing,
    pair: { zh, open: showing, companion: pane, onClose: close, title: matched && host ? host.title : label },
  };
}
