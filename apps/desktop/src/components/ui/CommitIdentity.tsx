import type { Locale } from "../../i18n/locales";
import { shortCommit } from "../../lib/commitIdentity";
import { CopyCommitButton } from "./CopyCommitButton";
import "./commitIdentity.scss";

export function CommitIdentity({ commit, locale, className = "" }: {
  commit: string;
  locale: Locale;
  className?: string | undefined;
}) {
  return <span className={`commit-identity${className ? ` ${className}` : ""}`}>
    <code title={commit}>{shortCommit(commit)}</code>
    <CopyCommitButton commit={commit} locale={locale} />
  </span>;
}
