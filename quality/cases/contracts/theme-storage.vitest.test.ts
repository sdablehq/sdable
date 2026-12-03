import assert from "node:assert/strict";
import { test } from "vitest";
import { defaultAppearance } from "../../../apps/desktop/src/preferences/appearance.ts";
import { readStoredPreferences, reconcileStoredPreferences, writeStoredPreferences } from "../../../apps/desktop/src/preferences/themeStorage.ts";

function memoryStorage(initial: Record<string, string> = {}) {
  const entries = new Map(Object.entries(initial));
  return {
    entries,
    getItem: (key: string) => entries.get(key) ?? null,
    setItem: (key: string, value: string) => { entries.set(key, value); },
  };
}

test("existing formal v1 themes remain intact for mode-specific semantic recovery", () => {
  const original = defaultAppearance();
  original.dark = { accent: "#55c9c0", background: "#181818", foreground: "#202020", contrast: 50 };
  original.light.background = "#f5f5f5";
  original.uiFont = "serif";
  const storage = memoryStorage({ "sdable.theme": "dark", "sdable.appearance.v1": JSON.stringify(original) });
  const loaded = readStoredPreferences(storage);
  assert.equal(loaded.readError, false, "semantic validation belongs to mode projection, not storage parsing");
  assert.deepEqual(loaded.value.appearance, original);
  assert.equal(storage.entries.get("sdable.appearance.v1"), JSON.stringify(original), "reading never repairs or overwrites the original");
  writeStoredPreferences(storage, { ...loaded.value, theme: "light" }, "theme");
  assert.equal(storage.entries.get("sdable.appearance.v1"), JSON.stringify(original), "mode switches preserve the original v1 bytes");
  assert.equal(storage.entries.get("sdable.theme"), "light");
});

test("unreadable configuration reports failure and remains untouched by reading", () => {
  const storage = memoryStorage({ "sdable.appearance.v1": "{broken" });
  const loaded = readStoredPreferences(storage);
  assert.equal(loaded.readError, true);
  assert.deepEqual(loaded.value.appearance, defaultAppearance());
  assert.equal(storage.entries.get("sdable.appearance.v1"), "{broken");
  const denied = { getItem: (_key: string): string | null => { throw new Error("denied"); } };
  assert.equal(readStoredPreferences(denied).readError, true);
});

test("theme and appearance writes surface storage failures for explicit retry", () => {
  const storage = memoryStorage();
  const value = readStoredPreferences(storage).value;
  const denied = { setItem: (_key: string, _value: string): void => { throw new Error("quota"); } };
  assert.throws(() => writeStoredPreferences(denied, value), /quota/);
  writeStoredPreferences(storage, value);
  assert.equal(storage.entries.get("sdable.theme"), "system");
  assert.deepEqual(JSON.parse(storage.entries.get("sdable.appearance.v1")!), defaultAppearance());
});

test("a failed local write survives a storage event while unrelated preferences still sync", () => {
  const local = { theme: "dark" as const, appearance: defaultAppearance() };
  local.appearance.uiFont = "serif";
  const incoming = { theme: "light" as const, appearance: defaultAppearance() };
  incoming.appearance.codeSize = 17;
  const themePending = reconcileStoredPreferences(local, incoming, "theme");
  assert.equal(themePending.theme, "dark");
  assert.equal(themePending.appearance.codeSize, 17);
  const appearancePending = reconcileStoredPreferences(local, incoming, "appearance");
  assert.equal(appearancePending.theme, "light");
  assert.equal(appearancePending.appearance.uiFont, "serif");
  const focusedAppearance = reconcileStoredPreferences(local, incoming, "appearance", { uiFont: "serif" });
  assert.equal(focusedAppearance.appearance.uiFont, "serif");
  assert.equal(focusedAppearance.appearance.codeSize, 17, "an unrelated external appearance edit is retained");
  assert.deepEqual(reconcileStoredPreferences(local, incoming, "all"), local);
});
