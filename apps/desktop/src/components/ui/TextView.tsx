import { MarkdownView } from "./MarkdownView";
import "./TextView.scss";

export function TextView({ text }: { text: string }) {
  return <MarkdownView className="text-view" content={text} />;
}
