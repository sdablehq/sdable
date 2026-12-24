import type { Locale } from "./locales";

export const LOCALE_KEY = "sdable.locale";

export function readLocale(onReadError?: (error: unknown) => void): Locale {
  try {
    const saved = typeof window === "undefined" ? null : window.localStorage.getItem(LOCALE_KEY);
    if (saved === "zh-CN" || saved === "en-US") return saved;
  } catch (error) {
    onReadError?.(error);
  }
  const language = typeof navigator === "undefined" ? "" : navigator.language;
  return /^zh(?:-|$)/i.test(language) ? "zh-CN" : "en-US";
}
