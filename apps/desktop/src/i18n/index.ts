import { useEffect, useMemo } from "react";
import { applicationStore } from "../state/application/applicationStore";
import { useApplicationStore } from "../state/application/useApplicationStore";
import { locales, type Locale, type Translation } from "./locales";
import { LOCALE_KEY, readLocale } from "./localePreference";
import { reportError } from "../lib/errorReporting";

export function useLocale() {
  if (applicationStore.getState().locale === null) {
    const locale = readLocale(error => reportError(error, { observationKey: "locale:startup-read", severity: "warning" }));
    applicationStore.setState({ locale });
  }
  const locale = useApplicationStore(data => data.locale)!;
  const setLocale = (next: Locale) => {
    try { if (typeof window !== "undefined") window.localStorage.setItem(LOCALE_KEY, next); }
    catch (error) { reportError(error); throw error; }
    applicationStore.setState({ locale: next });
  };
  useEffect(() => { document.documentElement.lang = locale; }, [locale]);
  const t = useMemo<Translation>(() => locales[locale], [locale]);
  return { locale, setLocale, t };
}
