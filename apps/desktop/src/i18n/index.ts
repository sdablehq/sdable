import { useEffect, useMemo } from "react";
import { applicationStore } from "../state/application/applicationStore";
import { useApplicationStore } from "../state/application/useApplicationStore";
import { locales, type Locale, type Translation } from "./locales";
import { reportError } from "../lib/errorReporting";

function readLocale(): Locale | null {
  try { return typeof window === "undefined" ? null : window.localStorage.getItem("sdable.locale") as Locale | null; }
  catch (error) { reportError(error, { observationKey: "locale:startup-read", severity: "warning" }); return null; }
}


export function useLocale() {
  if (applicationStore.getState().locale === null) applicationStore.setState({ locale: readLocale() ?? "zh-CN" });
  const locale = useApplicationStore(data => data.locale)!;
  const setLocale = (next: Locale) => {
    try { if (typeof window !== "undefined") window.localStorage.setItem("sdable.locale", next); }
    catch (error) { reportError(error); throw error; }
    applicationStore.setState({ locale: next });
  };
  useEffect(() => { document.documentElement.lang = locale; }, [locale]);
  const t = useMemo<Translation>(() => locales[locale], [locale]);
  return { locale, setLocale, t };
}
