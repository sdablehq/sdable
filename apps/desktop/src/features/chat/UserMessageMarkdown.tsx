import { useEffect, useMemo, type ReactNode } from "react";
import { useAuiState } from "@assistant-ui/react";
import { markdownComponents } from "./AssistantMarkdown";
import type { MarkdownAst } from "./presentation/markdownAst";
import { executeMarkdown } from "./presentation/markdownExecution";
import { MarkdownWaiting } from "./presentation/markdownPreparation";
import { MarkdownAstBody } from "./presentation/markdownView";
import { useMarkdownArtifact } from "./presentation/useMarkdownArtifact";

export type UserMessagePreviewStatus = "preparing" | "ready" | "failed";

export function UserMessageSourceText() {
  const text = useAuiState((state) => state.part.type === "text" ? state.part.text : "");
  return <p className="assistant-message__user-source">{text}</p>;
}

export function UserMessageMarkdownPreview({
  text,
  attempt,
  source,
  onStatus,
}: {
  text: string;
  attempt: number;
  source: ReactNode;
  onStatus: (status: UserMessagePreviewStatus) => void;
}) {
  const identity = useMemo(() => ({ text, attempt }), [text, attempt]);
  const { artifact, pending, error } = useMarkdownArtifact<MarkdownAst>(
    "hast",
    text,
    (signal) => executeMarkdown(text, signal),
    "full",
    undefined,
    identity,
  );
  const ready = artifact !== undefined && !pending;
  useEffect(() => {
    onStatus(error ? "failed" : ready ? "ready" : "preparing");
  }, [error, ready, onStatus]);
  if (!ready)
    return <>
      {source}
      {error && <MarkdownWaiting error={error} />}
    </>;
  return <div className="markdown-content assistant-markdown assistant-message__user-preview" data-markdown-preview="true">
    <MarkdownAstBody artifact={artifact} components={markdownComponents} />
  </div>;
}
