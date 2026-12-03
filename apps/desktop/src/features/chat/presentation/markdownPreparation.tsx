import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { ErrorProjection } from "../../../components/ui/ErrorProjection";
import { useLocale } from "../../../i18n";
import type { ApplicationCommandError } from "../../../lib/errors";
type Notice = { error?: ApplicationCommandError | undefined };
type Publish = (id: object, notice: Notice | null) => void;
const PreparationContext = createContext<Publish | null>(null);
export function MarkdownPreparationProvider({
  children,
}: {
  children: ReactNode;
}) {
  const [notices, setNotices] = useState(new Map<object, Notice>());
  const publish = useCallback<Publish>(
    (id, notice) =>
      setNotices((previous) => {
        if (notice === null && !previous.has(id)) return previous;
        if (
          notice !== null &&
          previous.get(id)?.error === notice.error &&
          previous.has(id)
        )
          return previous;
        const next = new Map(previous);
        if (notice === null) next.delete(id);
        else next.set(id, notice);
        return next;
      }),
    [],
  );
  const { t, locale } = useLocale();
  const errors = [...notices.values()].flatMap((notice) =>
    notice.error ? [notice.error] : [],
  );
  return (
    <PreparationContext.Provider value={publish}>
      {children}
      {notices.size > 0 && <div style={{ minHeight: 22 }} data-markdown-preparation-slot="true">
        {errors.length > 0 ? (
          errors.map((error, index) => (
            <ErrorProjection
              key={index}
              error={error}
              fallback={t.agentBodyPreparationFailed(t.unknownError)}
              locale={locale}
              compact
            />
          ))
        ) : notices.size > 0 ? (
          <span role="status" data-markdown-waiting="true">
            {t.agentBodyPreparing}
          </span>
        ) : null}
      </div>}
    </PreparationContext.Provider>
  );
}
export function MarkdownWaiting({
  error,
  deferFor,
}: {
  error?: ApplicationCommandError | undefined;
  deferFor?: object | string | undefined;
}) {
  const publish = useContext(PreparationContext),
    id = useRef({});
  const [shownFor, setShownFor] = useState<{ value: object | string }>();
  const deferred = publish !== null && deferFor !== undefined && !error;
  const visible = !deferred || shownFor?.value === deferFor;
  useEffect(() => {
    if (!deferred || deferFor === undefined) return;
    const timer = setTimeout(() => setShownFor({ value: deferFor }), 150);
    return () => clearTimeout(timer);
  }, [deferred, deferFor]);
  useLayoutEffect(() => {
    if (!publish) return;
    publish(id.current, visible ? { error } : null);
    return () => publish(id.current, null);
  }, [publish, error, visible]);
  const { t, locale } = useLocale();
  if (publish || !visible) return null;
  return error ? (
    <ErrorProjection
      error={error}
      fallback={t.agentBodyPreparationFailed(t.unknownError)}
      locale={locale}
      compact
    />
  ) : (
    <span role="status" data-markdown-waiting="true">
      {t.agentBodyPreparing}
    </span>
  );
}
