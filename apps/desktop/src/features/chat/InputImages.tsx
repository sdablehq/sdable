import { Image } from "antd";
import {
  AttachmentPrimitive,
  useAuiState,
  type Attachment,
  type ImageMessagePartProps,
} from "@assistant-ui/react";
import { useEffect, useState } from "react";
import { useLocale } from "../../i18n";
import "./inputImages.scss";

export const USER_IMAGE_PREVIEW = {
  movable: true,
  scalable: true,
  mask: null,
} as const;

function useAttachmentPreview(attachment: Attachment) {
  const file = attachment.type === "image" ? attachment.file : undefined;
  const contentSource = attachment.content?.find(
    (part) => part.type === "image",
  )?.image;
  const [preview, setPreview] = useState<{ file: File; url: string }>();
  useEffect(() => {
    if (!file) return;
    const url = URL.createObjectURL(file);
    setPreview({ file, url });
    return () => URL.revokeObjectURL(url);
  }, [file]);
  return file && preview?.file === file ? preview.url : contentSource;
}

function InputImage({
  source,
  name,
  className,
  preview = false,
}: {
  source: string;
  name: string;
  className: string;
  preview?: boolean;
}) {
  const { locale } = useLocale();
  const [failedSource, setFailedSource] = useState<string>();
  const unavailable = locale === "zh-CN" ? "图片不可用" : "Image unavailable";
  const displayable = /^(data:image\/|blob:|https?:\/\/)/i.test(source);
  if (!displayable || failedSource === source) {
    return (
      <span
        className={`${className} input-image--unavailable`}
        role="img"
        aria-label={`${name}: ${unavailable}`}
      >
        {unavailable}
      </span>
    );
  }
  if (preview) {
    return (
      <Image
        src={source}
        alt={name}
        className={className}
        preview={USER_IMAGE_PREVIEW}
        onError={() => setFailedSource(source)}
      />
    );
  }
  return (
    <img
      src={source}
      alt={name}
      className={className}
      onError={() => setFailedSource(source)}
    />
  );
}

export function UserInputImage({ image }: ImageMessagePartProps) {
  const { locale } = useLocale();
  return (
    <InputImage
      source={image}
      name={locale === "zh-CN" ? "输入图片" : "Input image"}
      className="input-image--message"
      preview
    />
  );
}

export function UserMessageImage({
  source,
  name,
}: {
  source: string;
  name: string;
}) {
  return (
    <InputImage
      source={source}
      name={name}
      className="input-image--message"
      preview
    />
  );
}

export function ComposerImageAttachment({
  removeLabel,
  onRemove,
}: {
  removeLabel: string;
  onRemove: () => void;
}) {
  const attachment = useAuiState((state) => state.attachment);
  const source = useAttachmentPreview(attachment);
  return (
    <div className="assistant-composer__attachment">
      {source && (
        <InputImage
          source={source}
          name={attachment.name}
          className="input-image--composer"
        />
      )}
      <span className="assistant-composer__attachment-name">
        {attachment.name}
      </span>
      <AttachmentPrimitive.Remove
        className="assistant-composer__attachment-remove"
        aria-label={removeLabel}
        onClick={onRemove}
      >
        ×
      </AttachmentPrimitive.Remove>
    </div>
  );
}
