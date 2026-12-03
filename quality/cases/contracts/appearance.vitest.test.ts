import assert from "node:assert/strict";
import { test } from "vitest";
import { appearanceVariables, colorContrast, defaultAppearance, defaultTheme, importTheme, sidebarColorProjection, themeColorVariables, validAppearance, validSize, validTheme, validateThemeColors } from "../../../apps/desktop/src/preferences/appearance.ts";

function variable(values: Readonly<Record<string, string | undefined>>, key: string): string {
  const value = values[key];
  assert.ok(value, `Missing appearance variable ${key}`);
  return value;
}

test("appearance validates complete independent themes and rejects unsafe imports atomically", () => {
  const value = defaultAppearance();
  assert.equal(value.uiSize, 14);
  assert.equal(value.codeSize, 12);
  assert.equal(validAppearance(value), true);
  value.contentFont = "serif";
  assert.equal("assistant" in value, false);
  assert.deepEqual(importTheme(JSON.stringify(value.light)), value.light);
  for (const patch of [{ accent: "red; color: white" }, { background: "#fff" }, { uiFont: "url(remote)" }, { uiWeight: 900 }, { uiFont: ["system"] }, { contrast: NaN }, { contrast: 101 }, { unknown: true }]) {
    assert.equal(validTheme({ ...defaultTheme(), ...patch }), false);
    assert.throws(() => importTheme(JSON.stringify({ ...defaultTheme(), ...patch })));
  }
  assert.throws(() => importTheme("{"));
  assert.throws(() => importTheme("{}"));
  for (const size of ["12", 0, 25, 12.5, NaN, Infinity, null]) assert.equal(validSize(size), false);
  assert.equal(validSize(10), true);
  assert.equal(validSize(24), true);
});

test("appearance projection separates content, UI and code without redefining semantic ramps", () => {
  const value = defaultAppearance();
  const initial = appearanceVariables(value, "light");
  assert.equal(initial["--font-weight-content"], "450");
  value.contentWeight = 500;
  assert.equal(appearanceVariables(value, "light")["--font-weight-content"], "500");
  value.contentFont = "serif";
  value.contentWeight = 600;
  const updated = appearanceVariables(value, "light");
  assert.match(variable(updated,"--font-family-content"), /Georgia/);
  for (const key of Object.keys(initial).filter((key) => !key.includes("content"))) assert.equal(updated[key], initial[key]);
  value.codeSize = 20;
  const code = appearanceVariables(value, "light");
  assert.equal(code["--appearance-code-size"], "20px");
  assert.equal(code["--appearance-ui-size"], "14px");
  assert.equal(code["--font-size-body"], undefined);
  assert.equal(code["--color-text"], "#1f2328", "defaults project the same palette as CSS");
});

test("theme color projection supports contrast, readable accent labels and default restoration", () => {
  const value = defaultAppearance();
  value.light.accent = "#ffffff";
  value.light.background = "#f5eeee";
  value.light.foreground = "#221111";
  const vars = appearanceVariables(value, "light");
  assert.equal(vars["--color-accent-contrast"], "#000000");
  assert.equal(vars["--color-text"], "#221111");
  assert.equal(vars["--color-editor"], "#f5eeee");
  assert.match(variable(vars,"--color-sidebar"), /^#/);
  value.light.accent = "#000000";
  assert.equal(appearanceVariables(value, "light")["--color-accent-contrast"], "#ffffff");
  value.light = defaultTheme();
  assert.equal(appearanceVariables(value, "light")["--color-editor"], "#ffffff");
});



test("fonts are shared across themes and invalid font settings are rejected", () => {
  const value = defaultAppearance();
  value.uiFont = "serif";
  value.contentWeight = 600;
  value.dark.foreground = "#f0f0f0";
  const light = appearanceVariables(value, "light");
  const dark = appearanceVariables(value, "dark");
  for (const key of Object.keys(light).filter((key) => key.includes("font") || key.includes("appearance"))) assert.equal(light[key], dark[key]);
  assert.equal(dark["--color-text"], "#f0f0f0");
  for (const patch of [{ uiFont: "invalid" }, { contentWeight: 900 }, { codeFont: [] }]) {
    assert.equal(validAppearance({ ...value, ...patch }), false);

  }
});

test("semantic-invalid mode stays available for repair while only its projection is safe", () => {
  const appearance = defaultAppearance();
  appearance.dark = { accent: "#ffffff", background: "#181818", foreground: "#333333", contrast: 50 };
  assert.equal(validAppearance(appearance), true, "structural loading must retain original seeds");
  assert.equal(validateThemeColors(appearance.dark, "dark"), "foreground-contrast");
  assert.deepEqual(themeColorVariables(appearance.dark, "dark"), themeColorVariables(defaultTheme(), "dark"));
  assert.equal(appearance.dark.foreground, "#333333");
  appearance.dark.foreground = "#f0f0f0";
  assert.equal(validateThemeColors(appearance.dark, "dark"), null);
  assert.equal(themeColorVariables(appearance.dark, "dark")["--color-accent"], "#ffffff");
});

test("default and custom modes preserve readable information, focus and dark surface boundaries", () => {
  for (const mode of ["light", "dark"] as const) {
    for (const contrast of [0, 50, 100]) {
      const theme = contrast === 50 ? defaultTheme() : { ...defaultTheme(), contrast };
      assert.equal(validateThemeColors(theme, mode), null, `${mode} contrast ${contrast}`);
      const vars = themeColorVariables(theme, mode);
      for (const surface of ["--color-editor", "--color-panel", "--color-surface-raised", "--color-widget", "--color-hover", "--color-selected"]) {
        assert.ok(colorContrast(variable(vars,"--color-text"), variable(vars,surface)) >= 4.5, `${mode} text on ${surface}`);
        assert.ok(colorContrast(variable(vars,"--color-text-muted"), variable(vars,surface)) >= 4.5, `${mode} muted on ${surface}`);
        assert.ok(colorContrast(variable(vars,"--color-focus"), variable(vars,surface)) >= 3, `${mode} focus on ${surface}`);
      }
      if (mode === "dark") for (const [a, b] of [["--color-editor", "--color-surface-raised"], ["--color-surface-muted", "--color-surface-raised"], ["--color-surface-raised", "--color-widget"]] as const) {
        assert.ok(colorContrast(variable(vars,a), variable(vars,b)) >= 1.15, `${a} versus ${b}`);
      }
    }
  }
  const dark = themeColorVariables(defaultTheme(), "dark");
  assert.deepEqual([dark["--color-editor"], dark["--color-surface-muted"], dark["--color-surface-raised"], dark["--color-widget"]], ["#181818", "#202020", "#2c2c2c", "#363636"]);
});

test("custom seeds remain literal and accent does not control caret or readable accent text", () => {
  for (const mode of ["light", "dark"] as const) {
    for (const contrast of [0, 50, 100]) {
      const theme = { accent: "#ffffff", background: mode === "light" ? "#f5eeee" : "#101820", foreground: mode === "light" ? "#221111" : "#f4f2e8", contrast };
      assert.equal(validateThemeColors(theme, mode), null, `${mode} custom contrast ${contrast}`);
      const vars = themeColorVariables(theme, mode);
      assert.equal(vars["--color-editor"], theme.background);
      assert.equal(vars["--color-text"], theme.foreground);
      assert.equal(vars["--color-accent"], theme.accent);
      assert.equal(vars["--color-focus"], theme.foreground);
      assert.ok(colorContrast(variable(vars,"--color-accent-readable"), variable(vars,"--color-widget")) >= 4.5);
      if (mode === "dark") assert.notEqual(vars["--color-widget"], vars["--color-surface-raised"]);
    }
  }
});

test("sidebar projection respects requested translucency and falls back to solid", () => {
  const translucent = sidebarColorProjection(defaultTheme(), "light", true);
  assert.equal(translucent.translucent, true);
  assert.match(translucent.color, /^rgba\(/);
  assert.deepEqual(sidebarColorProjection(defaultTheme(), "light", false), { color: "#f0f1f3", translucent: false });
});

test("accepted extreme themes keep known button, status and colored-message pairs readable", () => {
  const candidates = [
    ["light", "#ffffff", "#000000", "#000000"],
    ["light", "#f5eeee", "#221111", "#ffffff"],
    ["dark", "#000000", "#ffffff", "#ffffff"],
    ["dark", "#303030", "#f0f0f0", "#000000"],
  ] as const;
  for (const [mode, background, foreground, accent] of candidates) for (const contrast of [0, 50, 100]) {
    const theme = { accent, background, foreground, contrast };
    assert.equal(validateThemeColors(theme, mode), null, `${mode} ${background} ${contrast}`);
    const vars = themeColorVariables(theme, mode);
    for (const family of ["accent", "manage", "danger"]) for (const state of ["surface", "surface-hover", "surface-pressed"]) {
      assert.ok(colorContrast(variable(vars,`--button-${family}-text`), variable(vars,`--button-${family}-${state}`)) >= 4.5, `${family} ${state}`);
    }
    for (const [text, surface] of [
      ["--button-assist-text", "--button-assist-surface"],
      ["--button-assist-icon-text", "--button-assist-surface"],
      ["--button-remove-text", "--button-remove-surface-pressed"],
      ["--color-text", "--color-info"],
      ["--color-text-muted", "--color-info"],
      ["--color-accent-contrast", "--color-accent"],
      ["--color-danger-contrast", "--color-danger"],
    ] as const) assert.ok(colorContrast(variable(vars,text), variable(vars,surface)) >= 4.5, `${text} on ${surface}`);
    for (const surface of ["--color-agent-claude-surface", "--color-agent-pi-surface", "--color-agent-opencode-surface"]) {
      assert.ok(colorContrast(variable(vars,"--color-text"), variable(vars,surface)) >= 4.5);
      assert.ok(colorContrast(variable(vars,"--color-text-muted"), variable(vars,surface)) >= 4.5);
      assert.ok(colorContrast(variable(vars,"--color-accent-readable"), variable(vars,surface)) >= 4.5);
    }
    assert.ok(colorContrast(variable(vars,"--button-danger-surface"), variable(vars,"--color-surface-raised")) >= 3);
  }
});

test("sidebar translucency checks status and all identity marks at both backdrop endpoints", () => {
  const themes = [
    ["light", { accent: "#ffffff", background: "#f5eeee", foreground: "#221111", contrast: 100 }],
    ["dark", { accent: "#000000", background: "#101820", foreground: "#f4f2e8", contrast: 0 }],
  ] as const;
  for (const [mode, theme] of themes) {
    assert.equal(validateThemeColors(theme, mode), null);
    const projection = sidebarColorProjection(theme, mode, true);
    const vars = themeColorVariables(theme, mode);
    if (mode === "light") assert.equal(projection.translucent, false, "a valid theme may need a solid sidebar when identity marks fail both backdrop endpoints");
    if (!projection.translucent) {
      assert.equal(projection.color, vars["--color-sidebar"]);
      continue;
    }
    const match = /^rgba\((\d+), (\d+), (\d+), (0\.\d+)\)$/.exec(projection.color);
    assert.ok(match);
    const base = [Number(match[1]), Number(match[2]), Number(match[3])];
    const alpha = Number(match[4]);
    assert.ok(alpha >= .78 && alpha < 1);
    for (const endpoint of [0, 255]) {
      const composite = `#${base.map((channel) => Math.round(channel * alpha + endpoint * (1 - alpha)).toString(16).padStart(2, "0")).join("")}`;
      for (const key of ["--color-text", "--color-text-muted"]) assert.ok(colorContrast(variable(vars,key), composite) >= 4.5, `${mode} ${key}`);
      for (const key of ["--color-focus", "--color-danger", "--color-warning", "--color-stage-current", "--color-project-dot", "--color-session-origin", ...Array.from({ length: 32 }, (_, index) => `--color-change-identity-${index}`)]) {
        assert.ok(colorContrast(variable(vars,key), composite) >= 3, `${mode} ${key}`);
      }
    }
  }
});
