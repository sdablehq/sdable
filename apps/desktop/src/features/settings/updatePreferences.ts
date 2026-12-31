const key = "sdable.app.automaticUpdateChecks";
export const preferenceChanged = "sdable-update-preference";
export function automaticChecks() {
  try { return localStorage.getItem(key) !== "off"; }
  catch { return false; }
}
export function setAutomaticChecks(enabled: boolean) {
  try { localStorage.setItem(key, enabled ? "on" : "off"); }
  catch { return false; }
  window.dispatchEvent(new Event(preferenceChanged));
  return true;
}

export function localizedNotes(notes: string, locale: string) {
  const parts = notes.split(/^### (English|简体中文)\s*$/m);
  const index = parts.indexOf(locale === "zh-CN" ? "简体中文" : "English");
  const section = index >= 0 ? parts[index + 1] : parts[1] === "English" ? parts[2] : undefined;
  return (section || notes).trim()
    .replace(/^#### /gm, "")
    .replace(/ \(\[[a-f0-9]+\]\(https:\/\/github\.com\/[^)]+\/commit\/[a-f0-9]+\)\)/gi, "")
    .replace(/\*\*([^*\n]+)\*\*/g, "$1");
}
