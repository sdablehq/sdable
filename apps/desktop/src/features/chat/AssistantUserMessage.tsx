import { InputBlocks } from "./InputBlocks";
import { useCallback, useMemo, useRef, useState, type ReactNode } from "react";
import { ActionBarPrimitive, MessagePrimitive } from "@assistant-ui/react";
import type { SessionEvent } from "../../types/session";
import type { ProjectStore } from "../../state/project/projectStore";
import type { SessionMessageInput } from "../../lib/desktop";
import { completeInputPreview } from "../projects/history/inputPreviewHandoff";
import { locales, type Locale } from "../../i18n/locales";
import { inputMessageContent } from "../../lib/predefinedMessage";
import { SdableMessageStatic, UserMessageDisclosure } from "./UserMessageDisclosure";
import { CodeIcon, EditIcon, EyeIcon } from "../../components/ui/icons";
import { EditDecisionGroup } from "../../components/ui/EditDecisionGroup";
import { IconButton } from "../../components/ui/IconButton";
import { AssistantLongText, UnloadedImages } from "./AssistantLongContent";
import { UserInputImage } from "./InputImages";
import { UserInputSequence } from "./UserInputSequence";
import { isInteractionResponseEvent } from "./interactionTimeline";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import { UserMessageMarkdownPreview, UserMessageSourceText, type UserMessagePreviewStatus } from "./UserMessageMarkdown";

function delegatedDisplay(event: SessionEvent, parentId: string | null | undefined, locale: Locale) {
  return <><small>{parentId ? locale === "zh-CN" ? "父 Agent" : "Parent Agent" : locale === "zh-CN" ? "子 Agent" : "Subagent"}</small><span>{inputMessageContent(event)}</span></>;
}

export function UserMessage({ structured, event, project, preview, awaitingTranscript, sessionId, editable, editLabel, cancelLabel, sendLabel, onEdit, locale, delegatedParentSessionId, ordinaryContinuation = false, leadingAction }: { structured?: SessionMessageInput["structured"]; project?: ProjectStore | undefined; preview?: SessionMessageInput | undefined; event?: SessionEvent | undefined; awaitingTranscript: boolean; sessionId?: string | undefined; editable: boolean; editLabel: string; cancelLabel: string; sendLabel: string; onEdit?: ((eventId: string, content: string) => Promise<void>) | undefined; locale: Locale; delegatedParentSessionId?: string | null | undefined; ordinaryContinuation?: boolean; leadingAction?: ReactNode }) {
  const [editing, setEditing] = useState(false);
  const [value, setValue] = useState(() => inputMessageContent(event));
  const [submitting, setSubmitting] = useState(false);
  const submittingRef = useRef(false);

  const interactionResponse = event ? isInteractionResponseEvent(event) : false;
  const delegated = event?.source === "delegated";
  const command = event?.source === "sdable" && !interactionResponse && !ordinaryContinuation
    && (event.kind === "humanCommand" || event.kind === "systemNotice" || event.parts.some(part => part.kind === "text" && part.id === `${event.eventId}:task`));
  const task = command && (event.parts?.some((part) => part.kind === "text" && part.text.trim()) || Boolean(event.images?.length));
  const defaultPart = command ? event.parts.find(part => part.kind === "text" && part.id === `${event.eventId}:task`) : undefined;
  const humanPart = command ? event.parts.find(part => part.kind === "text" && part.id === `${event.eventId}:human`) : undefined;
  const textRange = event?.parts.find(part => part.kind === "text")?.displayRanges?.text;
  const bodyRange = event?.parts.length === 0 ? event.contentRange : undefined;
  const rangedText = structured ? undefined : textRange ?? bodyRange;
  const rangePrefix = rangedText && event ? (textRange ? event.parts.find(part => part.kind === "text")?.text ?? "" : event.content) : "";
  const handoff = project && sessionId && event && preview ? { project, sessionId, eventId: event.eventId } : undefined;
  const ranges = event?.imageRanges;
  const plainText = structured?.text ?? (event ? inputMessageContent(event) : "");
  useUnsavedDraft(project?.projectId, "user-message-edit", editing && value !== plainText);
  const readable = (!structured || !!structured.text) && Boolean(event) && !command && !delegated && (Boolean(rangedText) || Boolean(plainText.trim()));

  const [reading, setReading] = useState<"source" | "preview">("source");
  const [previewAttempt, setPreviewAttempt] = useState(0);
  const [previewStatus, setPreviewStatus] = useState<UserMessagePreviewStatus>("preparing");
  const [rangeText, setRangeText] = useState<string>();
  const handoffRef = useRef(handoff);
  handoffRef.current = handoff;
  const reportPreviewStatus = useCallback((status: UserMessagePreviewStatus) => setPreviewStatus(status), []);
  const completeRange = useMemo(() => rangedText
    ? (text: string) => {
      setRangeText(text);
      const current = handoffRef.current;
      if (current) completeInputPreview(current.project, current.sessionId, current.eventId, { range: rangedText, text });
    }
    : undefined, [rangedText]);
  const totalImages = (event?.images?.length ?? 0) + (ranges?.length ?? 0);
  const orderedAvailable = Boolean(event && !command && !delegated && !rangedText
    && event.imageOffsets?.length && event.imageOffsets.length === totalImages);
  const readingPreview = reading === "preview";
  const previewReady = orderedAvailable ? readingPreview : readingPreview && previewStatus === "ready";
  const labels = locales[locale];
  const toggleReading = () => {
    if (!readingPreview) {
      setPreviewStatus("preparing");
      setPreviewAttempt(attempt => attempt + 1);
      setReading("preview");
      return;
    }
    if (previewStatus === "failed") {
      setPreviewStatus("preparing");
      setPreviewAttempt(attempt => attempt + 1);
      return;
    }
    setReading("source");
  };

  if (editing) {
    return <form className="assistant-message__edit" onSubmit={async (submitEvent) => {
      submitEvent.preventDefault();
      const content = value.trim();
      if (!event || !content || !onEdit || submittingRef.current) return;
      submittingRef.current = true;
      setSubmitting(true);
      try {
        await onEdit(event.eventId, content);
        setEditing(false);
      } catch {
      } finally {
        submittingRef.current = false;
        setSubmitting(false);
      }
    }}>
      <textarea autoFocus value={value} onChange={(changeEvent) => setValue(changeEvent.target.value)} disabled={submitting} />
      <EditDecisionGroup className="assistant-message__edit-actions" confirmLabel={sendLabel} cancelLabel={cancelLabel} confirmType="submit" onCancel={() => { setValue(inputMessageContent(event)); setEditing(false); }} confirmDisabled={!value.trim()} busy={submitting} />
    </form>;
  }

  const rangedSource = rangedText && event
    ? <AssistantLongText sessionId={sessionId} range={rangedText} prefix={rangePrefix}
        generating={false} locale={locale} formatMarkdown={false} preview={preview?.content} onComplete={completeRange} />
    : null;
  const plainSource = <MessagePrimitive.Parts components={{ Text: UserMessageSourceText, Image: () => null }} />;
  const previewText = rangedText ? rangeText : plainText;
  const source = structured ? <p className="assistant-message__user-source">{structured.text}</p> : rangedSource ?? plainSource;
  const textReading = readingPreview && previewText !== undefined && (rangedText !== undefined || Boolean(previewText.trim()))
    ? <UserMessageMarkdownPreview text={previewText} attempt={previewAttempt} source={source} onStatus={reportPreviewStatus} />
    : source;
  const loadedImages = !ranges?.length && event?.images?.length
    ? <MessagePrimitive.Parts components={{ Text: () => null, Image: UserInputImage }} />
    : null;
  // Keep the image reader mounted when the text range resolves first.
  const groupedImages = Boolean(event && !command && !delegated
    && totalImages > 0 && !orderedAvailable);
  const unloadedImages = ranges?.length && !orderedAvailable
    ? <UnloadedImages sessionId={sessionId} ranges={ranges} locale={locale}
        inline={command || delegated ? undefined : event?.images} preview={preview?.images} onComplete={handoff && !command && !delegated ? (images =>
          completeInputPreview(handoff.project, handoff.sessionId, handoff.eventId, { ranges, images })) : undefined} />
    : null;
  const groupedMedia = ranges?.length ? unloadedImages : loadedImages;
  return <>
    <div className="assistant-message__user-line">
    {leadingAction}
    <div data-awaiting-transcript={awaitingTranscript || undefined} className={`assistant-message__user-bubble${command ? " assistant-message__user-bubble--command" : ""}${delegated ? " assistant-message__user-bubble--delegated" : ""}`}>
      {readable && <div className="assistant-message__user-preview-action">
        <IconButton purpose="assist" className="assistant-message__user-preview-button"
          label={previewReady ? labels.userMessageViewSource : labels.userMessagePreviewMarkdown}
          onClick={toggleReading}>
          {previewReady ? <CodeIcon size={13} aria-hidden="true" /> : <EyeIcon size={13} aria-hidden="true" />}
        </IconButton>
      </div>}
      <div className="assistant-message__user-content">{delegated && event ? delegatedDisplay(event, delegatedParentSessionId, locale) : command
          ? task
            ? <UserMessageDisclosure title={event.content}><MessagePrimitive.Parts>{({ part }) => {
              if (part.type === "image") return <UserInputImage {...part} />;
              if (part.type !== "text") return null;
              const id = part.providerMetadata?.sdable?.partId;
              const human = humanPart && id === humanPart.id;
              const range = part.providerMetadata?.sdable?.contentRange as SessionEvent["contentRange"];
              if (!part.text && !range) return null;
              return <>{human && Boolean(defaultPart?.text.trim() || defaultPart?.displayRanges?.text) && <hr className="user-message-disclosure__divider" />}
                <div className={human ? "user-message-disclosure__human" : "user-message-disclosure__default"}>
                  {range ? <AssistantLongText sessionId={sessionId} range={range} prefix={part.text} generating={false} locale={locale} formatMarkdown={false} />
                    : part.text}
                </div></>;
            }}</MessagePrimitive.Parts></UserMessageDisclosure>
            : <SdableMessageStatic title={event.content} />
          : structured && !structured.text && !orderedAvailable ? loadedImages
          : orderedAvailable && event
            ? <UserInputSequence content={structured?.text ?? event.content} offsets={event.imageOffsets!} inlineImages={event.images ?? []}
                sessionId={sessionId} ranges={ranges ?? []}
                readingPreview={readingPreview} attempt={previewAttempt} locale={locale}
                imageName={locale === "zh-CN" ? "输入图片" : "Input image"}
                onLoaded={handoff && !command && !delegated ? (images =>
                  completeInputPreview(handoff.project, handoff.sessionId, handoff.eventId, { ranges: ranges ?? [], images })) : undefined} />
            : groupedImages
              ? <>{groupedMedia}{textReading}</>
              : <>{textReading}{loadedImages}</>}
        {(!groupedImages || (structured && !structured.text)) ? unloadedImages : null}
        {structured && <InputBlocks blocks={structured.blocks} locale={locale} />}</div>
    </div>
    </div>
    {!structured && editable && onEdit && <ActionBarPrimitive.Root className="assistant-message__actions" autohide="always"><IconButton purpose="assist" className="assistant-message__edit-button" label={editLabel} onClick={() => { setValue(inputMessageContent(event)); setEditing(true); }}><EditIcon size={13} aria-hidden="true" /></IconButton></ActionBarPrimitive.Root>}
  </>;
}
