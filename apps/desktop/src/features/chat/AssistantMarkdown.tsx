import { MarkdownLink } from "../../components/ui/MarkdownLink";
import { MarkdownImage } from "../../components/ui/MarkdownImage";
import "../../components/ui/markdown.scss";
import "@assistant-ui/react-markdown/styles/dot.css";
import type { CodeHeaderProps } from "@assistant-ui/react-markdown";
import type { Components } from "react-markdown";
import {
  createContext,
  memo,
  useContext,
  useRef,
  useState,
  type ComponentPropsWithoutRef,
  type ReactNode,
} from "react";
import { useAuiState } from "@assistant-ui/react";
import { copyText } from "../../lib/clipboard";
import { useLocale } from "../../i18n";
import { ActionButton } from "../../components/ui/ActionButton";
import { MermaidDiagram } from "../../components/ui/MermaidDiagram";
import {
  MarkdownTable,
  MarkdownTableCell,
  MarkdownTableHeaderCell,
} from "../../components/ui/MarkdownTable";
import type { SyntaxHighlighterProps } from "@assistant-ui/react-markdown";
import { markdownNodeLanguage } from "./presentation/markdownMetadata";
import { MarkdownPreparationProvider } from "./presentation/markdownPreparation";
import { MarkdownViewport } from "./presentation/markdownViewport";
import {
  MarkdownCodeText,
  WorkerMarkdownBody,
  MarkdownWaiting,
  useMarkdownScan,
  markdownViewMetrics,
  resetMarkdownViewMetrics,
  type MarkdownScanSnapshot,
} from "./presentation/markdownView";
import {
  ChatRenderCacheProvider,
  useChatRenderCache,
} from "../../components/ui/chatRenderCache";

export const markdownRenderMetrics = Object.assign(markdownViewMetrics, {
  blockRenders: 0,
  fullParses: 0,
  tailParses: 0,
});

export function resetMarkdownRenderMetrics(): void {
  resetMarkdownViewMetrics();
  markdownRenderMetrics.parseCalls = 0;
  markdownRenderMetrics.parsedCharacters = 0;
  markdownRenderMetrics.blockRenders = 0;
  markdownRenderMetrics.fullParses = 0;
  markdownRenderMetrics.tailParses = 0;
}

function CodeHeader({ language, code }: CodeHeaderProps) {
  const { t } = useLocale();
  const [copied, setCopied] = useState(false);
  async function copyCode() {
    await copyText(code);
    setCopied(true);
    window.setTimeout(() => setCopied(false), 1500);
  }
  return (
    <div className="assistant-code-header">
      <span>{<MarkdownCodeText text={language || "code"} />}</span>
      <ActionButton
        type="button"
        purpose="assist"
        onClick={() => void copyCode()}
      >
        {copied ? t.copied : t.copy}
      </ActionButton>
    </div>
  );
}

const GeneratingContext = createContext(false);

function isMermaid(node: SyntaxHighlighterProps["node"]) {
  return (
    Array.isArray(node?.properties?.className) &&
    node.properties.className.includes("language-mermaid")
  );
}
function MermaidCode({
  node,
  code,
  components: { Pre, Code },
}: SyntaxHighlighterProps) {
  const generating = useContext(GeneratingContext);
  return isMermaid(node) ? (
    <MermaidDiagram source={code} generating={generating} />
  ) : (
    <Pre>
      <Code node={node}>
        {typeof code === "string" ? <MarkdownCodeText text={code} /> : code}
      </Code>
    </Pre>
  );
}

function MermaidHeader(props: CodeHeaderProps) {
  const classes = props.node?.properties?.className;
  const language = Array.isArray(classes)
    ? classes.find(
        (value) => typeof value === "string" && value.startsWith("language-"),
      )
    : undefined;
  return isMermaid(props.node) ? null : (
    <CodeHeader
      {...props}
      language={
        typeof language === "string" ? language.slice(9) : props.language
      }
    />
  );
}
const languageComponents = {
  mermaid: { SyntaxHighlighter: MermaidCode, CodeHeader: MermaidHeader },
};

type MarkdownNode = SyntaxHighlighterProps["node"];
type PreProps = ComponentPropsWithoutRef<"pre"> & { node?: MarkdownNode };
type CodeProps = ComponentPropsWithoutRef<"code"> & { node?: MarkdownNode };
const PreContext = createContext<Omit<PreProps, "children"> | null>(null);

function merged<T extends { className?: string | undefined }>(
  defaults: T,
  props: T,
): T {
  const className = [defaults.className, props.className]
    .filter(Boolean)
    .join(" ");
  return { ...defaults, ...props, ...(className ? { className } : {}) };
}

function DefaultPre({ node: _node, ...rest }: PreProps) {
  return <pre {...rest} />;
}
function DefaultCode({ node: _node, ...rest }: CodeProps) {
  return <code {...rest} />;
}
function DefaultCodeBlockContent({
  node,
  components: { Pre, Code },
  code,
}: {
  node?: MarkdownNode;
  components: {
    Pre: (props: PreProps) => ReactNode;
    Code: (props: CodeProps) => ReactNode;
  };
  code: ReactNode;
}) {
  return (
    <Pre>
      <Code node={node}>
        {typeof code === "string" ? <MarkdownCodeText text={code} /> : code}
      </Code>
    </Pre>
  );
}
function PreOverride({ children, node: _node, ...rest }: PreProps) {
  return (
    <PreContext.Provider value={rest as Omit<PreProps, "children">}>
      {children}
    </PreContext.Provider>
  );
}

function CodeOverride({ node, className, children, ...props }: CodeProps) {
  const preProps = useContext(PreContext);
  const codeProps = { node, className, ...props } as CodeProps;
  if (preProps === null)
    return (
      <DefaultCode {...codeProps}>
        {typeof children === "string" ? (
          <MarkdownCodeText text={children} />
        ) : (
          children
        )}
      </DefaultCode>
    );
  const Pre = (next: PreProps) => (
    <DefaultPre {...merged(preProps as PreProps, next)} />
  );
  const Code = (next: CodeProps) => (
    <DefaultCode {...merged(codeProps, next)} />
  );
  const language = markdownNodeLanguage(node);
  if (typeof children !== "string")
    return (
      <DefaultCodeBlockContent
        node={node}
        components={{ Pre, Code }}
        code={children}
      />
    );
  const override =
    language === "mermaid" ? languageComponents.mermaid : undefined;
  const SyntaxHighlighter =
    override?.SyntaxHighlighter ?? DefaultCodeBlockContent;
  const Header = override?.CodeHeader ?? CodeHeader;
  return (
    <>
      <Header node={node} language={language || "unknown"} code={children} />
      {language ? (
        <SyntaxHighlighter
          node={node}
          components={{ Pre, Code }}
          language={language}
          code={children}
        />
      ) : (
        <DefaultCodeBlockContent
          node={node}
          components={{ Pre, Code }}
          code={<MarkdownCodeText text={children} />}
        />
      )}
    </>
  );
}

export const markdownComponents = {
  pre: PreOverride,
  code: CodeOverride,
  a: MarkdownLink,
  img: MarkdownImage,
  table: MarkdownTable,
  th: MarkdownTableHeaderCell,
  td: MarkdownTableCell,
} as Components;

function MarkdownBody({
  text,
  generating,
  phase = "block",
  endsDocument = true,
  identity,
}: {
  text: string;
  generating: boolean;
  endsDocument?: boolean;
  phase?: "full" | "tail" | "block";
  identity?: object | undefined;
}) {
  return (
    <GeneratingContext.Provider value={generating}>
      <WorkerMarkdownBody
        text={text}
        components={markdownComponents}
        endsDocument={endsDocument}
        phase={phase}
        identity={identity}
      />
    </GeneratingContext.Provider>
  );
}

const MarkdownBlock = memo(
  function MarkdownBlock({
    source,
    generating,
    identity,
    tail,
    endsDocument,
  }: {
    source: string;
    generating: boolean;
    identity: object;
    tail: boolean;
    endsDocument: boolean;
  }) {
    if (!tail) markdownRenderMetrics.blockRenders += 1;
    return (
      <MarkdownBody
        text={source}
        generating={generating}
        identity={identity}
        endsDocument={endsDocument}
        phase={generating && tail ? "tail" : "block"}
      />
    );
  },
  (previous, next) =>
    previous.identity === next.identity &&
    previous.generating === next.generating &&
    previous.tail === next.tail &&
    previous.endsDocument === next.endsDocument,
);

const FullMarkdown = memo(function FullMarkdown({
  text,
  generating = true,
  identity,
}: {
  text: string;
  generating?: boolean;
  identity?: object | undefined;
}) {
  return (
    <MarkdownBody
      text={text}
      generating={generating}
      phase="full"
      identity={identity}
    />
  );
});

function IncrementalMarkdown({
  text,
  generating,
  identity,
}: {
  text: string;
  generating: boolean;
  identity?: object | undefined;
}) {
  const { artifact, error, pending } = useMarkdownScan(text, identity);
  const scan = artifact?.value;
  if (!scan) return <MarkdownWaiting error={error} />;
  if (scan.fallback || scan.blockCount === 0)
    return (
      <>
        <FullMarkdown text={text} generating={generating} identity={identity} />
        {pending && <MarkdownWaiting error={error} deferFor={identity ?? text} />}
      </>
    );
  return (
    <>
      <MarkdownBlocks
        scan={scan}
        generating={generating}
      />
      {pending && <MarkdownWaiting error={error} deferFor={identity ?? text} />}
    </>
  );
}
function MarkdownBlocks({
  scan,
  generating,
}: {
  scan: MarkdownScanSnapshot;
  generating: boolean;
}) {
  const count = scan.blockCount + Number(!!scan.tail);
  const row = (index: number) => index < scan.blockCount ? scan.rows[index]! : scan.tail!;
  return (
    <MarkdownViewport
      count={count}
      getKey={(index) => row(index).key}
      estimate={(index) =>
        Math.max(32, Math.ceil(row(index).source.length / 80) * 20)
      }
      render={(index) => (
        <MarkdownBlock
          source={row(index).source}
          generating={generating}
          identity={row(index).identity}
          endsDocument={index === count - 1}
          tail={!!scan.tail && index === scan.blockCount}
        />
      )}
    />
  );
}

function AssistantMarkdownImpl({ generating }: { generating: boolean }) {
  return (
    <div className="markdown-content assistant-markdown" data-status={generating ? "running" : undefined}>
      <MarkdownPreparationProvider>
        <MarkdownSlot generating={generating} />
      </MarkdownPreparationProvider>
    </div>
  );
}

function useMarkdownSourceIdentity() {
  return useAuiState((state) => {
    if (state.part.type !== "text") return undefined;
    const value = state.part.providerMetadata?.sdable;
    return value !== null && typeof value === "object" ? value : undefined;
  });
}
function MarkdownSlot({ generating }: { generating: boolean }) {
  const identity = useMarkdownSourceIdentity();
  const text = useAuiState((state) =>
    state.part.type === "text" ? state.part.text : "",
  );
  return <IncrementalMarkdown text={text} generating={generating} identity={identity} />;
}

export const AssistantMarkdown = memo(function AssistantMarkdown({
  generating,
}: {
  generating: boolean;
}) {
  const cache = useChatRenderCache();
  const localScope = useRef({});
  return cache ? (
    <AssistantMarkdownImpl generating={generating} />
  ) : (
    <ChatRenderCacheProvider scope={localScope.current}>
      <AssistantMarkdownImpl generating={generating} />
    </ChatRenderCacheProvider>
  );
});
