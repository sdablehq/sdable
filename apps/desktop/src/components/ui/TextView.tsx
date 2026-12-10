import { MarkdownView } from "./MarkdownView";
import "./TextView.scss";

export function TextView({ text, source = false }: { text: string; source?: boolean }) {
  if (source) return <pre className="text-view__source" tabIndex={0}><code>{text}</code></pre>;
  return <MarkdownView className="text-view" content={text} />;
}
