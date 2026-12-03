import {
  createElement,
  memo,
  useRef,
  type ElementType,
  type RefCallback,
} from "react";
import { useChatRenderCache } from "../../../components/ui/chatRenderCache";
import { executeMarkdown } from "./markdownExecution";
import { scanMarkdownBlocks, type MarkdownScan } from "./markdownBlocks";
import {
  markdownRetainedBytes,
  markdownOrderedValue,
  markdownColumnCount,
} from "./markdownMetadata";
import { MarkdownViewport } from "./markdownViewport";
import { MarkdownFlowViewport } from "./markdownFlowViewport";
import { MarkdownWaiting as Waiting } from "./markdownPreparation";
import {
  prepareMarkdownBlocks,
  type MarkdownScanSnapshot,
} from "./markdownBlockRows";
import {
  useMarkdownArtifact as useArtifact,
  type MarkdownArtifact as Artifact,
} from "./useMarkdownArtifact";
import { markdownViewMetrics } from "./markdownViewMetrics";
import type { MarkdownAst } from "./markdownAst";
export type { MarkdownAst } from "./markdownAst";
export type {
  MarkdownBlockSnapshot,
  MarkdownScanSnapshot,
} from "./markdownBlockRows";
export {
  markdownViewMetrics,
  resetMarkdownViewMetrics,
} from "./markdownViewMetrics";

export function useMarkdownScan(source: string, identity?: object) {
  const cache = useChatRenderCache();
  const live = useRef<
    | {
        cache: typeof cache;
        scan: MarkdownScan;
        snapshot: MarkdownScanSnapshot;
      }
    | undefined
  >(undefined);
  const readable = useRef<
    { cache: typeof cache; value: MarkdownScanSnapshot } | undefined
  >(undefined);
  const result = useArtifact<MarkdownScanSnapshot>(
    "scan",
    source,
    () => {
      const previous = live.current?.cache === cache ? live.current : undefined;
      const blockOwner = previous?.scan.state.blocks;
      const scan = scanMarkdownBlocks(previous?.scan, source);
      const baseline =
        readable.current?.cache === cache
          ? readable.current.value
          : previous?.snapshot;
      const prepared = prepareMarkdownBlocks(
        scan,
        baseline,
        blockOwner === scan.state.blocks && previous?.snapshot === baseline,
      );
      const snapshot = {
        text: scan.text,
        blockCount: scan.blocks.length,
        ...prepared,
        fallback: scan.fallback,
        reason: scan.reason,
      };
      live.current = { cache, scan, snapshot };
      return snapshot;
    },
    undefined,
    (value) =>
      value.text.length * 2 + (value.rows.length + Number(!!value.tail)) * 384,
    identity,
  );
  if (result.artifact && !result.pending)
    readable.current = { cache, value: result.artifact.value };
  return result;
}
export { Waiting as MarkdownWaiting };
function properties(node: MarkdownAst) {
  const out: Record<string, unknown> = {};
  for (const [key, value] of Object.entries(node.properties ?? {})) {
    const name =
      key === "ariaDescribedBy"
        ? "aria-describedby"
        : key === "ariaLabel"
          ? "aria-label"
          : key === "dataFootnotes"
            ? "data-footnotes"
            : key === "dataFootnoteRef"
              ? "data-footnote-ref"
              : key === "dataFootnoteBackref"
                ? "data-footnote-backref"
                : key;
    out[name] = Array.isArray(value) ? value.join(" ") : value;
  }
  if (node.tagName === "img") out.loading = "lazy";
  return out;
}
const TEXT_WINDOW = 2048;
export function MarkdownCodeText({ text }: { text: string }) {
  if (text.length <= TEXT_WINDOW) {
    markdownViewMetrics.textCharacters += text.length;
    return text;
  }
  return (
    <MarkdownViewport
      inline
      count={Math.ceil(text.length / TEXT_WINDOW)}
      getKey={(index) => String(index)}
      estimate={() => Math.ceil(TEXT_WINDOW / 100) * 20}
      render={(index) => {
        let offset = index * TEXT_WINDOW,
          end = Math.min(text.length, offset + TEXT_WINDOW);
        const splitsScalar = (at: number) =>
          at > 0 &&
          at < text.length &&
          /[\uD800-\uDBFF]/.test(text.charAt(at - 1)) &&
          /[\uDC00-\uDFFF]/.test(text.charAt(at));
        if (splitsScalar(offset)) offset--;
        if (splitsScalar(end)) end--;
        markdownViewMetrics.textCharacters += Math.min(
          TEXT_WINDOW,
          text.length - offset,
        );
        return text.slice(offset, end);
      }}
    />
  );
}
function AstNode({
  node,
  artifact,
  path,
  components,
  measure,
  virtualIndex,
  documentEnd,
}: {
  node: MarkdownAst;
  artifact: Artifact<MarkdownAst>;
  path: string;
  components: Record<string, ElementType>;
  measure?: RefCallback<HTMLElement>;
  virtualIndex?: number;
  documentEnd?: boolean;
}) {
  if (node.type === "text" || node.type === "raw") {
    return <MarkdownCodeText text={node.value ?? ""} />;
  }

  const plainCode =
    node.tagName === "code" &&
    node.children?.length === 1 &&
    node.children[0]?.type === "text";
  const inlineParent = /^(p|h[1-6]|a|em|strong|del|span)$/.test(
    node.tagName ?? "",
  );
  const tag = node.tagName ?? "span";
  const baseProps = {
    ...properties(node),
    ...(documentEnd && tag === "p" ? { "data-markdown-document-end": true } : {}),
    ...(components[tag] ? { node } : {}),
    ...(measure ? { ref: measure, "data-index": virtualIndex } : {}),
    ...(markdownOrderedValue(node) !== undefined
      ? { value: markdownOrderedValue(node) }
      : {}),
  };
  if (
    !inlineParent &&
    tag !== "pre" &&
    tag !== "code" &&
    (node.children?.length ?? 0) > 32
  ) {
    const children = node.children!;
    return createElement(
      components[tag] ?? tag,
      baseProps,
      <MarkdownFlowViewport
        columns={markdownColumnCount(node)}
        parent={tag}
        count={children.length}
        estimate={(index) =>
          children[index]?.type === "text" ? 0 : tag === "tr" ? 160 : 40
        }
        render={(index, ref) => (
          <AstNode
            key={index}
            node={children[index]!}
            artifact={artifact}
            path={`${path}.${index}`}
            components={components}
            measure={ref}
            virtualIndex={index}
          />
        )}
      />,
    );
  }
  if (inlineParent && (node.children?.length ?? 0) > 128) {
    const children = node.children!;
    const tag = node.tagName!;
    return createElement(
      components[tag] ?? tag,
      baseProps,
      <MarkdownViewport
        inline
        count={children.length}
        getKey={(index) => String(index)}
        estimate={(index) =>
          Math.max(
            1,
            ((children[index]?.position?.end.offset ?? 8) -
              (children[index]?.position?.start.offset ?? 0)) *
              0.2,
          )
        }
        render={(index) => (
          <AstNode
            node={children[index]!}
            artifact={artifact}
            path={`${path}.${index}`}
            components={components}
          />
        )}
      />,
    );
  }
  const plainText =
    node.children?.length === 1 &&
    node.children[0]?.type === "text" &&
    (node.children[0].value?.length ?? 0) <= TEXT_WINDOW;
  if (plainText)
    markdownViewMetrics.textCharacters += node.children![0]!.value?.length ?? 0;
  const children =
    plainCode || plainText
      ? [node.children![0]!.value]
      : (node.children ?? []).map((child, index) => (
          <AstNode
            key={index}
            node={child}
            artifact={artifact}
            path={`${path}.${index}`}
            components={components}
          />
        ));
  markdownViewMetrics.materialized++;
  if (node.type === "root") return children;
  return createElement(components[tag] ?? tag, baseProps, ...children);
}
function AstDocument({
  artifact,
  components,
  endsDocument = false,
}: {
  endsDocument?: boolean;
  artifact: Artifact<MarkdownAst>;
  components: Record<string, ElementType>;
}) {
  const nodes = artifact.value.children ?? [];
  return (
    <MarkdownViewport
      count={nodes.length}
      getKey={(index) => String(index)}
      estimate={(index) => {
        const node = nodes[index]!;
        const length =
          (node.position?.end.offset ?? 0) - (node.position?.start.offset ?? 0);
        return node.type === "text"
          ? 0
          : Math.max(20, Math.ceil(length / 100) * 20);
      }}
      render={(index) => (
        <AstNode
          documentEnd={endsDocument && index === nodes.length - 1}
          node={nodes[index]!}
          artifact={artifact}
          path={String(index)}
          components={components}
        />
      )}
    />
  );
}
export function MarkdownAstBody({
  artifact,
  components,
}: {
  artifact: Artifact<MarkdownAst>;
  components: Record<string, ElementType>;
}) {
  return <AstDocument artifact={artifact} components={components} />;
}

export const WorkerMarkdownBody = memo(function WorkerMarkdownBody({
  text,
  components,
  phase = "block",
  endsDocument = false,
  identity,
}: {
  text: string;
  components: Record<string, ElementType>;
  endsDocument?: boolean;
  phase?: "full" | "tail" | "block";
  identity?: object | undefined;
}) {
  const { artifact, error, pending } = useArtifact<MarkdownAst>(
    "hast",
    text,
    (signal) => executeMarkdown(text, signal),
    phase,
    markdownRetainedBytes,
    identity,
  );
  return artifact ? (
    <>
      <AstDocument artifact={artifact} components={components} endsDocument={endsDocument} />
      {pending && <Waiting error={error} deferFor={identity ?? text} />}
    </>
  ) : (
    <span
      style={{ display: "block", minHeight: 32 }}
      data-markdown-placeholder="true"
    >
      <Waiting error={error} />
    </span>
  );
});
