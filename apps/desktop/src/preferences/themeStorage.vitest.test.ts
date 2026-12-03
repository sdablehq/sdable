import assert from "node:assert/strict";
import { test } from "vitest";
import { defaultAppearance } from "./appearance.ts";
import { handOffLegacyAppearance, readStoredPreferences } from "./themeStorage.ts";

function memoryStorage(initial: Record<string, string> = {}) {
  const entries = new Map(Object.entries(initial));
  return {
    entries,
    getItem: (key: string) => entries.get(key) ?? null,
    setItem: (key: string, value: string) => { entries.set(key, value); },
    removeItem: (key: string) => { entries.delete(key); },
  };
}

test("preference read recovery retains the original browser exception for the terminal report boundary", () => {
  const failure = new Error("storage denied");
  const result = readStoredPreferences({ getItem() { throw failure; } });
  assert.equal(result.readError, true);
  assert.equal(result.error, failure);
  assert.equal(result.value.theme, "system");
});

test("invalid saved preferences retain the parse failure without overwriting the stored material", () => {
  const source = "{broken";
  const result = readStoredPreferences({ getItem(key) { return key === "sdable.appearance.v1" ? source : null; } });
  assert.equal(result.readError, true);
  assert.ok(result.error instanceof SyntaxError);
});

test("legacy appearance hands off its original bytes to the formal key once", () => {
  const saved = defaultAppearance();
  saved.light.foreground = "#123456";
  saved.uiSize = 18;
  const source = JSON.stringify(saved);
  const storage = memoryStorage({ "sdable.theme": "dark", "sdable.appearance.v4": source });

  handOffLegacyAppearance(storage);

  assert.equal(storage.entries.get("sdable.appearance.v1"), source);
  assert.equal(storage.entries.has("sdable.appearance.v4"), false);
  assert.equal(storage.entries.get("sdable.theme"), "dark");
  const loaded = readStoredPreferences(storage);
  assert.equal(loaded.readError, false);
  assert.deepEqual(loaded.value.appearance, saved);
});

test("the formal key wins and legacy bytes stay untouched when both exist", () => {
  const current = defaultAppearance();
  current.uiSize = 20;
  const storage = memoryStorage({
    "sdable.appearance.v1": JSON.stringify(current),
    "sdable.appearance.v4": JSON.stringify({ ...defaultAppearance(), uiSize: 18 }),
  });

  handOffLegacyAppearance(storage);

  assert.equal(storage.entries.get("sdable.appearance.v1"), JSON.stringify(current));
  assert.equal(storage.entries.get("sdable.appearance.v4"), JSON.stringify({ ...defaultAppearance(), uiSize: 18 }));
  assert.deepEqual(readStoredPreferences(storage).value.appearance, current);
});

test("a failed handoff keeps the legacy source and surfaces the failure", () => {
  const source = JSON.stringify(defaultAppearance());
  const storage = memoryStorage({ "sdable.appearance.v4": source });
  storage.setItem = () => { throw new Error("quota"); };

  assert.throws(() => handOffLegacyAppearance(storage), /quota/);
  assert.equal(storage.entries.get("sdable.appearance.v4"), source);
  assert.equal(storage.entries.has("sdable.appearance.v1"), false);
});
