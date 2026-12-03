import type { Translation } from "../../i18n/locales";

export function AcceptFinalMessage({ message, t }: { message: string | null; t: Translation }) {
  return <section aria-label={t.acceptFinalMessage}><strong>{t.acceptFinalMessage}</strong>
    {message == null ? <p>{t.acceptFinalMessageMissing}</p> : <pre style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>{message}</pre>}
  </section>;
}
