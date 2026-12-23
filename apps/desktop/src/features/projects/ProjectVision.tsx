import { useId, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { EyeIcon } from "../../components/ui/icons";
import { MarkdownView } from "../../components/ui/MarkdownView";
import type { Locale, Translation } from "../../i18n/locales";
import { copyText } from "../../lib/clipboard";
import { invoke } from "../../lib/desktop";
import { openLocalDocument } from "../../lib/localDocument";
import type { VisionDocument } from "../../state/project/contentData";
import { useContentRead } from "../../state/project/useContentRead";
import "./ProjectVision.scss";

type Labels = { locale: Locale; t: Translation };
type VisionProps = Labels & { projectId: string };

export function ProjectVision(props: VisionProps) {
  const [open, setOpen] = useState(false);
  return <>
    <button type="button" className="board-nav__link" aria-haspopup="dialog" onClick={event => {
      event.currentTarget.focus({ preventScroll: true });
      setOpen(true);
    }}>
      <EyeIcon aria-hidden="true" /><span>{props.t.vision}</span>
    </button>
    {open && <VisionDialog {...props} close={() => setOpen(false)} />}
  </>;
}

function VisionDialog({ projectId, locale, t, close }: VisionProps & { close: () => void }) {
  const instance = useId();
  const read = useContentRead(projectId, "visions", instance, instance,
    () => invoke<VisionDocument | null>("read_project_vision", { projectId }, { reportFailure: false }), true);
  return <Dialog labelledBy={instance} onClose={close} busy={read.loading}>
    <section className="confirmation-card project-vision">
      <header>
        <h2 id={instance}>{t.vision}</h2>
        <DialogCloseButton label={t.close} onClick={close} />
      </header>
      {read.loading ? <p role="status">{t.loading}</p>
        : read.error !== null ? <>
          <ErrorProjection error={read.error} title={t.visionReadFailed} locale={locale} compact />
          <ActionButton purpose="assist" onClick={read.retry}>{t.retry}</ActionButton>
        </> : read.value?.content.trim()
          ? <VisionReader document={read.value} locale={locale} t={t} />
          : <p role="status">{t.visionEmpty}</p>}
    </section>
  </Dialog>;
}

function VisionReader({ document: { path, content }, locale, t }: Labels & { document: VisionDocument }) {
  const [copied, setCopied] = useState(false);
  const [error, setError] = useState<unknown>(null);
  async function act(action: "copy" | "open") {
    setError(null);
    setCopied(false);
    try {
      if (action === "copy") {
        await copyText(content, { locale, title: t.visionCopy });
        setCopied(true);
      } else {
        await openLocalDocument(path, undefined);
      }
    } catch (reason) {
      setError(reason);
    }
  }
  return <>
    <MarkdownView className="project-vision__body" content={content} preserveSource source={{ kind: "document", path }} />
    <ErrorProjection compact error={error} locale={locale} />
    <footer>
      {copied && <span role="status">{t.copied}</span>}
      <ActionButton purpose="assist" onClick={() => void act("copy")}>{t.visionCopy}</ActionButton>
      <ActionButton purpose="assist" title={path} onClick={() => void act("open")}>{t.visionOpen}</ActionButton>
    </footer>
  </>;
}
