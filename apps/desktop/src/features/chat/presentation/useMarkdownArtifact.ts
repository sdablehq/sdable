import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  useChatRenderCache,
  type PreparedChatContent,
} from "../../../components/ui/chatRenderCache";
import { LatestMarkdown } from "./markdownLatest";
import {
  toAppResponseError,
  type ApplicationCommandError,
} from "../../../lib/errors";
import { markdownViewMetrics } from "./markdownViewMetrics";
export type MarkdownArtifact<T> = { value: T };
export function useMarkdownArtifact<T>(
  kind: string,
  source: string,
  prepare: (signal: AbortSignal) => T | Promise<T>,
  phase?: "full" | "tail" | "block",
  size?: (value: T) => number,
  contentIdentity?: object,
) {
  const cache = useChatRenderCache();
  const fallbackIdentity = useMemo(() => ({}), [cache, source]);
  const identity = contentIdentity ?? fallbackIdentity;
  const cached = cache?.getContent<MarkdownArtifact<T>>(kind, identity);
  const [state, setState] = useState<{
    identity: object;
    cache: typeof cache;
    artifact?: MarkdownArtifact<T>;
    artifactIdentity?: object;
    error?: ApplicationCommandError;
  }>({ identity, cache });
  const artifact =
    cached ??
    (state.artifactIdentity === identity && state.cache === cache
      ? state.artifact
      : undefined);
  const lastReadable = useRef<
    { cache: typeof cache; artifact: MarkdownArtifact<T> } | undefined
  >(undefined);
  useLayoutEffect(() => {
    if (artifact) lastReadable.current = { cache, artifact };
  }, [artifact, cache]);
  const owner = useRef<LatestMarkdown<MarkdownArtifact<T>> | undefined>(
    undefined,
  );
  useEffect(() => {
    const current = new LatestMarkdown<MarkdownArtifact<T>>();
    owner.current = current;
    return () => {
      current.dispose();
      owner.current = undefined;
    };
  }, [cache, kind]);
  useEffect(() => {
    let key: PreparedChatContent | undefined;
    owner.current?.submit({
      source,
      async run(signal) {
        key = cache?.prepareContent(kind, source, identity);
        const hit = key ? cache?.get<MarkdownArtifact<T>>(key.id) : undefined;
        if (hit) return hit;
        if (kind === "hast") {
          markdownViewMetrics.parseCalls++;
          markdownViewMetrics.parsedCharacters += source.length;
          if (phase === "tail") markdownViewMetrics.tailParses++;
          if (phase === "full") markdownViewMetrics.fullParses++;
        }
        return { value: await prepare(signal) };
      },
      done(result) {
        lastReadable.current = { cache, artifact: result };
        if (key)
          cache?.setContent(
            key,
            result,
            Math.max(
              256,
              size ? source.length * 2 + size(result.value) : source.length * 4,
            ),
          );
        setState({
          identity,
          cache,
          artifact: result,
          artifactIdentity: identity,
        });
      },
      failed(error) {
        setState((previous) => ({
          identity,
          cache,
          error: toAppResponseError(error, "Could not prepare message", {
            module: "assistant-markdown",
            scenario: "prepare-body",
          }),
          ...(previous.cache === cache && previous.artifact
            ? {
                artifact: previous.artifact,
                artifactIdentity: previous.artifactIdentity,
              }
            : {}),
        }));
      },
    });
  }, [identity, cache, kind]);
  const retained =
    lastReadable.current?.cache === cache
      ? lastReadable.current.artifact
      : undefined;
  const displayed = artifact ?? retained;
  useLayoutEffect(
    () =>
      displayed
        ? cache?.observeContent(kind, identity, "", !artifact)
        : undefined,
    [cache, kind, identity, displayed, artifact],
  );
  return {
    artifact: displayed,
    pending: !artifact,
    error:
      state.identity === identity && state.cache === cache
        ? state.error
        : undefined,
  };
}
