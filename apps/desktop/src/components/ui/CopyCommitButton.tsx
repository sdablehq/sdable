import type { Locale } from "../../i18n/locales";
import { copyText } from "../../lib/clipboard";
import { shortCommit } from "../../lib/commitIdentity";
import { IconButton } from "./IconButton";
import { CopyIcon } from "./icons";
import "./commitIdentity.scss";

export function CopyCommitButton({ commit, locale, className = "" }: {
  commit: string;
  locale: Locale;
  className?: string | undefined;
}) {
  const label = locale === "zh-CN"
    ? `复制提交号 ${shortCommit(commit)}`
    : `Copy commit ${shortCommit(commit)}`;
  return <IconButton purpose="assist" className={`commit-copy${className ? ` ${className}` : ""}`} label={label}
    onClick={() => void copyText(commit, { locale, title: label }).catch(() => undefined)}>
    <CopyIcon size={12} aria-hidden="true" />
  </IconButton>;
}
