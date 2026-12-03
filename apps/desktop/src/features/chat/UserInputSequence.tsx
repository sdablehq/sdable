import { useEffect } from "react";
import type { AgentContentRangeRef } from "../../types/session";
import type { Locale } from "../../i18n/locales";
import { orderedInputBlocks } from "./composerInputSequence";
import { UserMessageImage } from "./InputImages";
import { UserMessageMarkdownPreview } from "./UserMessageMarkdown";
import { inlineImageSourceIndexes, useInputImageSources } from "./inputImageSources";

export function UserInputSequence({
  content,
  offsets,
  inlineImages,
  sessionId,
  ranges,
  readingPreview,
  attempt,
  imageName,
  locale,
  onLoaded,
}: {
  content: string;
  offsets: readonly number[];
  inlineImages: readonly string[];
  sessionId: string | undefined;
  ranges: readonly AgentContentRangeRef[];
  readingPreview: boolean;
  attempt: number;
  imageName: string;
  locale: Locale;
  onLoaded?: ((images: string[]) => void) | undefined;
}) {
  const blocks = orderedInputBlocks(content, offsets);
  const { loaded, auto } = useInputImageSources({ sessionId, ranges });
  const inlineIndexes = inlineImageSourceIndexes(offsets.length, ranges);
  const inlineSources = new Map(inlineIndexes.map((imageIndex, position) => [imageIndex, inlineImages[position]]));
  const imageSource = (index: number) => inlineSources.get(index) ?? loaded?.get(index);
  const pending = locale === "zh-CN" ? "图片读取中" : "Loading image";
  const unavailable = locale === "zh-CN" ? "图片不可用" : "Image unavailable";
  const loadedKey = loaded ? [...loaded.entries()].map(([index, image]) => `${index}:${image.length}`).join(",") : "";
  useEffect(() => {
    if (!ranges.length || !loaded || !onLoaded) return;
    const images = Array.from({ length: offsets.length }, (_, index) => imageSource(index));
    if (images.every((image): image is string => Boolean(image))) onLoaded(images);
  }, [loadedKey]);
  if (!blocks) return null;
  return (
    <div ref={auto.ref} className="assistant-message__user-sequence" data-auto-read="true">
      {blocks.map((block, index) => {
        if (block.kind === "image") {
          const image = imageSource(block.index);
          if (image) {
            return <UserMessageImage key={index} source={image} name={imageName} />;
          }
          return (
            <span key={index} className="input-image--message input-image--pending" role="status">
              {auto.error || !sessionId ? unavailable : pending}
            </span>
          );
        }
        if (!block.text) return null;
        const fallback = <p className="assistant-message__user-source">{block.text}</p>;
        return readingPreview ? (
          <UserMessageMarkdownPreview
            key={index}
            text={block.text}
            attempt={attempt}
            source={fallback}
            onStatus={() => undefined}
          />
        ) : (
          <p key={index} className="assistant-message__user-source">{block.text}</p>
        );
      })}
    </div>
  );
}
