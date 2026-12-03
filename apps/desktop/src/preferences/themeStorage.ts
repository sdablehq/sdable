import { defaultAppearance, validAppearance, type Appearance } from "./appearance.ts";

export type ThemePreference = "system" | "light" | "dark";
export type StoredPreferences = { theme: ThemePreference; appearance: Appearance };
export type PreferenceLoad = { value: StoredPreferences; readError: boolean; error?: unknown };

const THEME_KEY = "sdable.theme";
const APPEARANCE_KEY = "sdable.appearance.v1";
const LEGACY_APPEARANCE_KEY = "sdable.appearance.v4";

export function handOffLegacyAppearance(storage: Pick<Storage, "getItem" | "setItem" | "removeItem">): void {
  if (storage.getItem(APPEARANCE_KEY) !== null) return;
  const legacy = storage.getItem(LEGACY_APPEARANCE_KEY);
  if (legacy === null) return;
  storage.setItem(APPEARANCE_KEY, legacy);
  storage.removeItem(LEGACY_APPEARANCE_KEY);
}

export function defaultPreferences(): StoredPreferences {
  return { theme: "system", appearance: defaultAppearance() };
}

export function readStoredPreferences(storage: Pick<Storage, "getItem">): PreferenceLoad {
  const defaults = defaultPreferences();
  try {
    const rawTheme = storage.getItem(THEME_KEY);
    const rawAppearance = storage.getItem(APPEARANCE_KEY);
    const appearance: unknown = rawAppearance === null ? defaults.appearance : JSON.parse(rawAppearance);
    const themeValid = rawTheme === null || rawTheme === "system" || rawTheme === "light" || rawTheme === "dark";
    const appearanceValid = validAppearance(appearance);
    return {
      value: {
        theme: rawTheme === "light" || rawTheme === "dark" ? rawTheme : "system",
        appearance: appearanceValid ? appearance : defaults.appearance,
      },
      readError: !themeValid || !appearanceValid,
      ...(!themeValid || !appearanceValid ? { error: new Error("Invalid saved appearance preferences") } : {}),
    };
  } catch (error) {
    return { value: defaults, readError: true, error };
  }
}

export type WriteTarget = "theme" | "appearance" | "all";

export function writeStoredPreferences(storage: Pick<Storage, "setItem">, value: StoredPreferences, target: WriteTarget = "all"): void {
  if (target !== "appearance") storage.setItem(THEME_KEY, value.theme);
  if (target !== "theme") storage.setItem(APPEARANCE_KEY, JSON.stringify(value.appearance));
}

export function isAppearanceStorageEvent(event: StorageEvent, storage: Storage): boolean {
  return event.storageArea === storage && (event.key === null || event.key === THEME_KEY || event.key === APPEARANCE_KEY);
}

export function reconcileStoredPreferences(local: StoredPreferences, incoming: StoredPreferences, pending: WriteTarget, appearancePatch: Partial<Appearance> | null = null): StoredPreferences {
  if (pending === "theme") return { theme: local.theme, appearance: incoming.appearance };
  return {
    theme: pending === "all" ? local.theme : incoming.theme,
    appearance: appearancePatch ? { ...incoming.appearance, ...appearancePatch } : local.appearance,
  };
}
