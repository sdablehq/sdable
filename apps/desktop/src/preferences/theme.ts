import { useEffect } from "react";
import { applicationStore, type AppliedPreferences as Preferences } from "../state/application/applicationStore";
import { useApplicationStore } from "../state/application/useApplicationStore";
import { reportError } from "../lib/errorReporting";
import { appearanceVariables, defaultTheme, validateThemeColors, sidebarColorProjection, validAppearance, type Appearance, type ColorMode } from "./appearance";
import { defaultPreferences, handOffLegacyAppearance, isAppearanceStorageEvent, readStoredPreferences, reconcileStoredPreferences, writeStoredPreferences, type StoredPreferences, type ThemePreference, type WriteTarget } from "./themeStorage";

export type { ThemePreference } from "./themeStorage";

function readPreferences(observationKey?: string, handOff = false): Preferences {
  if (typeof window === "undefined") return { ...defaultPreferences(), storageError: null, pendingWrite: null, pendingAppearancePatch: null };
  try {
    if (handOff) handOffLegacyAppearance(window.localStorage);
    const loaded = readStoredPreferences(window.localStorage);
    if (loaded.readError) reportError(loaded.error, { ...(observationKey === undefined ? {} : { observationKey }), severity: "warning" });
    return { ...loaded.value, storageError: loaded.readError ? "read" : null, pendingWrite: null, pendingAppearancePatch: null };
  } catch (error) {
    reportError(error, { ...(observationKey === undefined ? {} : { observationKey }), severity: "warning" });
    return { ...defaultPreferences(), storageError: "read", pendingWrite: null, pendingAppearancePatch: null };
  }
}

const preferencesRef = { get current(): Preferences { return applicationStore.getState().preferences!; } };
function publish(preferences: Preferences) { applicationStore.setState({ preferences }); }
function ensurePreferences() {
  if (!applicationStore.getState().preferences) publish(readPreferences("preferences:startup-read", true));
}
let consumers = 0;
let disposeProjection: (() => void) | undefined;
function mountAppearance() {
  const color = window.matchMedia("(prefers-color-scheme: dark)");
  const motion = window.matchMedia("(prefers-reduced-motion: reduce)");
  const transparency = window.matchMedia("(prefers-reduced-transparency: reduce)");
  const root = document.documentElement;
  let applied: string[] = [];
  const apply = () => {
    const { theme, appearance } = preferencesRef.current;
    const invalidThemes = { light: validateThemeColors(appearance.light, "light"), dark: validateThemeColors(appearance.dark, "dark") };
    for (const key of applied) root.style.removeProperty(key);
    const mode: ColorMode = theme === "system" ? (color.matches ? "dark" : "light") : theme;
    const effective = invalidThemes[mode] === null ? appearance[mode] : defaultTheme();
    const projected = { ...appearance, [mode]: effective };
    const sidebar = sidebarColorProjection(effective, mode, appearance.translucentSidebar && !transparency.matches);
    root.dataset.theme = mode;
    root.style.colorScheme = mode;
    root.dataset.pointerCursor = String(appearance.pointerCursor);
    root.dataset.reducedMotion = String(appearance.reducedMotion === "system" ? motion.matches : appearance.reducedMotion === "on");
    root.dataset.fontSmoothing = String(appearance.fontSmoothing);
    root.dataset.translucentSidebar = String(sidebar.translucent);
    const unavailable = appearance.translucentSidebar && !transparency.matches && !sidebar.translucent;
    if (applicationStore.getState().sidebarUnavailable !== unavailable) applicationStore.setState({ sidebarUnavailable: unavailable });
    const variables = { ...appearanceVariables(projected, mode), "--color-sidebar-projected": sidebar.color };
    applied = Object.keys(variables);
    for (const [key, value] of Object.entries(variables)) root.style.setProperty(key, value);
  };
  apply();
  color.addEventListener("change", apply);
  motion.addEventListener("change", apply);
  transparency.addEventListener("change", apply);
  const unsubscribe = applicationStore.subscribe((next, previous) => { if (next.preferences !== previous.preferences) apply(); });
  return () => {
    unsubscribe();
    color.removeEventListener("change", apply);
    motion.removeEventListener("change", apply);
    transparency.removeEventListener("change", apply);
    for (const key of applied) root.style.removeProperty(key);
  };
}
function mountStorage() {
  const sync = (event: StorageEvent) => {
    try {
      if (!isAppearanceStorageEvent(event, window.localStorage)) return;
      const incoming = readPreferences();
      const current = preferencesRef.current;
      if (current.storageError !== "write" || !current.pendingWrite) publish(incoming);
      else if (incoming.storageError !== "read") publish({ ...current, ...reconcileStoredPreferences(current, incoming, current.pendingWrite, current.pendingAppearancePatch) });
    } catch {
      if (preferencesRef.current.storageError !== "write") publish(readPreferences());
    }
  };
  window.addEventListener("storage", sync);
  return () => window.removeEventListener("storage", sync);
}
function acquirePreferences() {
  consumers += 1;
  if (consumers === 1) {
    const stopAppearance = mountAppearance();
    const stopStorage = mountStorage();
    disposeProjection = () => { stopAppearance(); stopStorage(); };
  }
  return () => { consumers -= 1; if (!consumers) { disposeProjection?.(); disposeProjection = undefined; } };
}

function save(next: StoredPreferences, target: WriteTarget, allowReplaceUnread = false, appearancePatch: Partial<Appearance> | null = null) {
  const current = preferencesRef.current;
  if (current.storageError === "read" && !allowReplaceUnread) {
    publish({ ...next, storageError: "read", pendingWrite: null, pendingAppearancePatch: null });
    return;
  }
  const writeTarget = current.storageError === "write" && current.pendingWrite && current.pendingWrite !== target ? "all" : target;
  let failed = false;
  try { writeStoredPreferences(window.localStorage, next, writeTarget); }
  catch (error) { reportError(error); failed = true; }
  const replacesAllAppearance = (target === "all" && !appearancePatch)
    || (current.pendingWrite === "all" && !current.pendingAppearancePatch);
  const pendingAppearancePatch = failed && writeTarget !== "theme" && !replacesAllAppearance
    ? { ...current.pendingAppearancePatch, ...appearancePatch } : null;
  publish({ ...next, storageError: failed ? "write" : null, pendingWrite: failed ? writeTarget : null, pendingAppearancePatch });
}
function setTheme(next: ThemePreference) {
  if (next !== preferencesRef.current.theme) save({ ...preferencesRef.current, theme: next }, "theme");
}
function setAppearance(patch: Partial<Appearance>): string | null {
  const current = preferencesRef.current;
  const next = { ...current.appearance, ...patch };
  if (!validAppearance(next)) return "invalid-theme";
  if (JSON.stringify(next) === JSON.stringify(current.appearance)) return null;
  for (const mode of ["light", "dark"] as const) {
    if (JSON.stringify(next[mode]) !== JSON.stringify(current.appearance[mode])) {
      const reason = validateThemeColors(next[mode], mode);
      if (reason !== null) return reason;
    }
  }
  save({ ...current, appearance: next }, "appearance", false, patch);
  return null;
}
function setThemeAppearance(mode: ColorMode, patch: Partial<Appearance[ColorMode]>, replace = false): string | null {
  const current = preferencesRef.current.appearance[mode];
  const candidate = replace ? patch as Appearance[ColorMode] : { ...current, ...patch };
  return mode === "light" ? setAppearance({ light: candidate }) : setAppearance({ dark: candidate });
}
function resetAppearance() { save(defaultPreferences(), "all", true); }
function retryStorage() {
  const current = preferencesRef.current;
  if (current.storageError === "read") publish(readPreferences(undefined, true));
  else if (current.storageError === "write") save(current, current.pendingWrite ?? "all", false, current.pendingAppearancePatch);
}
export function useTheme() {
  ensurePreferences();
  const preferences = useApplicationStore(data => data.preferences)!;
  const sidebarUnavailable = useApplicationStore(data => data.sidebarUnavailable);
  const { theme, appearance, storageError } = preferences;
  const invalidThemes = { light: validateThemeColors(appearance.light, "light"), dark: validateThemeColors(appearance.dark, "dark") };
  useEffect(acquirePreferences, []);

  return {
    theme, setTheme,
    appearanceSettings: { appearance, setAppearance, setThemeAppearance, resetAppearance, storageError, retryStorage, invalidThemes, sidebarUnavailable },
  };
}
export type AppearanceSettings = ReturnType<typeof useTheme>["appearanceSettings"];
