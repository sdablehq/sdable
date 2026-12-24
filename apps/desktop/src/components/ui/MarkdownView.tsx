import { workDestination } from "../../features/exploration/WorkMention";
import { MarkdownLink } from "./MarkdownLink";
import { MarkdownReferenceSourceProvider, useMarkdownReferenceSource } from "./markdownReferenceSource";
import { MarkdownImage } from "./MarkdownImage";
import { localImageDestination } from "../../lib/markdownImagePath";
import type { LocalDocumentSource } from "../../lib/localDocument";
import "./markdown.scss";
import ReactMarkdown, { defaultUrlTransform } from "react-markdown";
import remarkGfm from "remark-gfm";
import { expandMarkdownDocumentFences } from "../../lib/markdown";
import { createContext, memo, useContext, useMemo, isValidElement, type ReactElement, type ComponentProps } from "react";
import type { Components } from "react-markdown";
import { MermaidDiagram } from "./MermaidDiagram";
import { MarkdownTable, MarkdownTableCell, MarkdownTableHeaderCell } from "./MarkdownTable";

const GeneratingContext = createContext(false);
function MarkdownPre({ children, node: _node, ...props }: ComponentProps<"pre"> & { node?: unknown }) {
  const generating = useContext(GeneratingContext);
  const child = isValidElement(children) ? children as ReactElement<{ className?: string; children?: unknown }> : null;
  if (child?.props.className === "language-mermaid" && typeof child.props.children === "string") {
    return <MermaidDiagram source={child.props.children} generating={generating} />;
  }
  return <pre {...props}>{children}</pre>;
}

const components: Components = {
  a: MarkdownLink,
  pre: MarkdownPre,
  table: MarkdownTable,
  th: MarkdownTableHeaderCell,
  td: MarkdownTableCell,
};

const chatComponents: Components = { ...components, img: MarkdownImage };
function documentUrlTransform(url: string, key: string) {
  return key === "href" && workDestination.test(url) ? url : defaultUrlTransform(url);
}
function chatUrlTransform(url: string, key: string) {
  return documentUrlTransform(key === "src" ? localImageDestination(url) : url, key);
}

type MarkdownViewProps = {
  className?: string;
  content: string;
  generating?: boolean;
  preserveSource?: boolean;
  source?: LocalDocumentSource | null;
};

export const MarkdownView = memo(function MarkdownView({ className, content, generating = false, preserveSource = false, source }: MarkdownViewProps) {
  const markdown = useMemo(() => preserveSource ? content : expandMarkdownDocumentFences(content), [content, preserveSource]);
  const inherited = useMarkdownReferenceSource();
  const chat = (source ?? inherited)?.kind === "session";
  const body = <GeneratingContext.Provider value={generating}>
    <div className={["markdown-content", className].filter(Boolean).join(" ")}>
      <ReactMarkdown components={chat ? chatComponents : components} remarkPlugins={[remarkGfm]}
        urlTransform={chat ? chatUrlTransform : documentUrlTransform}>{markdown}</ReactMarkdown>
    </div>
  </GeneratingContext.Provider>;
  return source ? <MarkdownReferenceSourceProvider value={source}>{body}</MarkdownReferenceSourceProvider> : body;
});
