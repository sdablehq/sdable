import {
  useEffect,
  useLayoutEffect,
  useImperativeHandle,
  useRef,
  type ClipboardEvent,
  type KeyboardEvent,
} from "react";
import {
  ComposerAttachmentByIndexProvider,
  type Attachment,
} from "@assistant-ui/react";
import {
  applyMarkdownComposerEdit,
  markdownComposerEdit,
} from "./markdownComposerInput";
import { blocksBeforeOffset, IMAGE_MARKER } from "./composerInputSequence";
import { ComposerImageAttachment } from "./InputImages";

export type ComposerCaret = {
  blockIndex: number;
  localOffset: number;
  touched: boolean;
};

export type MarkerAttachment = { attachment: Attachment; index: number };

type ComposerInputBlocksProps = {
  draft: string;
  insertText?: import("react").Ref<(text: string) => void>;
  markerAttachments: readonly MarkerAttachment[];
  inputLabel: string;
  inputPlaceholder: string;
  removeAttachmentLabel: string;
  caret: { current: ComposerCaret };
  onDraftChange: (draft: string) => void;
  onRemoveAttachment: (index: number) => void;
  onRemoveMarker: (index: number) => void;
  onFilesPasted: (files: readonly File[]) => void;
  onSubmit: () => void;
  focusRequest: { current: number | null };
};

function AutoTextarea({
  value,
  onChange,
  onKeyDown,
  onSelect,
  onPaste,
  label,
  placeholder,
  hasAttachments,
  inputRef,
}: {
  value: string;
  onChange: (value: string) => void;
  onKeyDown: (event: KeyboardEvent<HTMLTextAreaElement>) => void;
  onSelect: (target: HTMLTextAreaElement) => void;
  onPaste: (event: ClipboardEvent<HTMLTextAreaElement>) => void;
  label: string;
  placeholder?: string | undefined;
  hasAttachments: boolean;
  inputRef: (element: HTMLTextAreaElement | null) => void;
}) {
  const ref = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${element.scrollHeight}px`;
  }, [value, hasAttachments]);
  return (
    <textarea
      ref={(element) => {
        ref.current = element;
        inputRef(element);
      }}
      rows={1}
      aria-label={label}
      placeholder={placeholder}
      value={value}
      onChange={(event) => onChange(event.target.value)}
      onKeyDown={onKeyDown}
      onPaste={onPaste}
      onSelect={(event) => onSelect(event.currentTarget)}
    />
  );
}

export function ComposerInputBlocks({
  draft,
  insertText,
  markerAttachments,
  inputLabel,
  inputPlaceholder,
  removeAttachmentLabel,
  caret,
  onDraftChange,
  onRemoveAttachment,
  onRemoveMarker,
  onFilesPasted,
  onSubmit,
  focusRequest,
}: ComposerInputBlocksProps) {
  const blocks = draft.split(IMAGE_MARKER);
  const blockRefs = useRef<Array<HTMLTextAreaElement | null>>([]);

  const setBlock = (index: number, value: string) => {
    const next = [...blocks];
    next[index] = value;
    onDraftChange(next.join(IMAGE_MARKER));
  };

  useImperativeHandle(insertText, () => (transcript: string) => {
    const index = caret.current.touched ? caret.current.blockIndex : blocks.length - 1;
    const target = blockRefs.current[index] ?? blockRefs.current.at(-1);
    if (!target) return;
    const text = transcript.replaceAll(IMAGE_MARKER, "").replace(/\r\n?/g, "\n");
    if (!text) return;
    const start = caret.current.touched ? target.selectionStart : target.value.length;
    const end = caret.current.touched ? target.selectionEnd : start;
    target.focus();
    const offset = start + text.length;
    if (!applyMarkdownComposerEdit(target, { kind: "replace", start, end, replacement: text,
      selectionStart: offset, selectionEnd: offset })) {
      target.setRangeText(text, start, end, "end");
      setBlock(blockRefs.current.indexOf(target), target.value);
    }
  });

  const updateCaret = (index: number, target: HTMLTextAreaElement) => {
    caret.current = {
      blockIndex: index,
      localOffset: target.selectionStart ?? 0,
      touched: true,
    };
  };

  const focusBlock = (index: number, localOffset: number) => {
    const target = blockRefs.current[index];
    if (!target) return;
    target.focus();
    target.setSelectionRange(localOffset, localOffset);
    caret.current = { blockIndex: index, localOffset, touched: true };
  };

  useEffect(() => {
    const requested = focusRequest.current;
    if (requested === null) return;
    focusRequest.current = null;
    let consumed = 0;
    for (const [index, block] of blocks.entries()) {
      if (requested < consumed + block.length || index === blocks.length - 1) {
        focusBlock(index, Math.max(0, requested - consumed));
        return;
      }
      consumed += block.length;
    }
  });

  const handleKeyDown =
    (index: number) => (event: KeyboardEvent<HTMLTextAreaElement>) => {
      if (event.defaultPrevented) return;
      if (event.nativeEvent.isComposing || event.nativeEvent.keyCode === 229)
        return;
      const target = event.currentTarget;
      const atStart = target.selectionStart === 0 && target.selectionEnd === 0;
      const atEnd =
        target.selectionStart === target.value.length &&
        target.selectionEnd === target.value.length;
      if (
        atStart &&
        index > 0 &&
        (event.key === "ArrowLeft" || event.key === "Backspace")
      ) {
        event.preventDefault();
        if (event.key === "Backspace") {
          onRemoveAttachment(index - 1);
          focusRequest.current = blocksBeforeOffset(blocks, index);
        } else {
          focusBlock(index - 1, blocks[index - 1]!.length);
        }
        return;
      }
      if (
        atEnd &&
        index < blocks.length - 1 &&
        (event.key === "ArrowRight" || event.key === "Delete")
      ) {
        event.preventDefault();
        if (event.key === "Delete") {
          onRemoveAttachment(index);
          focusRequest.current =
            blocksBeforeOffset(blocks, index) + target.value.length;
        } else {
          focusBlock(index + 1, 0);
        }
        return;
      }
      const edit = markdownComposerEdit(
        target.value,
        target.selectionStart,
        target.selectionEnd,
        {
          key: event.key,
          shiftKey: event.shiftKey,
          ctrlKey: event.ctrlKey,
          metaKey: event.metaKey,
          altKey: event.altKey,
        },
      );
      if (!edit) {
        if (event.key === "Enter" && !event.shiftKey) {
          event.preventDefault();
          onSubmit();
        }
        return;
      }
      if (applyMarkdownComposerEdit(target, edit)) {
        event.preventDefault();
        setBlock(index, target.value);
      }
    };

  const handlePaste = (event: ClipboardEvent<HTMLTextAreaElement>) => {
    const files = [...event.clipboardData.files];
    if (!files.length) return;
    event.preventDefault();
    onFilesPasted(files);
  };

  return (
    <div className="assistant-composer__blocks">
      {blocks.map((block, index) => (
        <div key={index} className="assistant-composer__block">
          {index > 0 && markerAttachments[index - 1] && (
            <ComposerAttachmentByIndexProvider index={markerAttachments[index - 1]!.index}>
              <ComposerImageAttachment
                removeLabel={removeAttachmentLabel}
                onRemove={() => onRemoveMarker(index - 1)}
              />
            </ComposerAttachmentByIndexProvider>
          )}
          <AutoTextarea
            value={block}
            hasAttachments={markerAttachments.length > 0}
            label={inputLabel}
            placeholder={index === 0 ? inputPlaceholder : undefined}
            inputRef={(element) => {
              blockRefs.current[index] = element;
            }}
            onChange={(value) => setBlock(index, value)}
            onSelect={(target) => updateCaret(index, target)}
            onPaste={handlePaste}
            onKeyDown={handleKeyDown(index)}
          />
        </div>
      ))}
    </div>
  );
}
