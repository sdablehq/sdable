import type { ColorMode, ThemeAppearance } from "./appearance.ts";

export const DEFAULT_THEME_COLORS: Record<ColorMode, Readonly<{ accent: string; background: string; foreground: string }>> = {
  light: { accent: "#0b817a", background: "#ffffff", foreground: "#1f2328" },
  dark: { accent: "#55c9c0", background: "#181818", foreground: "#f0f0f0" },
};

type Rgb = readonly [number, number, number];
type ThemeVariables = Record<keyof typeof DEFAULT_SURFACES.light, string> & Record<string, string>;
export type ThemeColorReason = "invalid-theme" | "foreground-contrast" | "surface-contrast" | "focus-contrast";

const DEFAULT_SURFACES = {
  light: {
    "--color-workbench": "#f9fafb", "--color-titlebar": "#f7f8fa", "--color-sidebar": "#f0f1f3",
    "--color-editor": "#ffffff", "--color-panel": "#f7f8fa", "--color-widget": "#ffffff", "--color-canvas": "#f5f6f8",
    "--color-surface": "#ffffff", "--color-surface-subtle": "#fafafa", "--color-surface-muted": "#f3f4f6",
    "--color-surface-strong": "#e8eaed", "--color-surface-raised": "#ffffff",
    "--color-hover": "#e9ebee", "--color-selected": "#e1e5ea",
    "--color-border-subtle": "#eceef1", "--color-border": "#dfe2e6", "--color-border-strong": "#c8cdd4",
    "--color-text": "#1f2328", "--color-text-muted": "#59616b", "--color-text-faint": "#8c959f", "--color-focus": "#1f2328",
  },
  dark: {
    "--color-workbench": "#202020", "--color-titlebar": "#202020", "--color-sidebar": "#202020",
    "--color-editor": "#181818", "--color-panel": "#202020", "--color-widget": "#363636", "--color-canvas": "#202020",
    "--color-surface": "#181818", "--color-surface-subtle": "#202020", "--color-surface-muted": "#202020",
    "--color-surface-strong": "#333333", "--color-surface-raised": "#2c2c2c",
    "--color-hover": "#383838", "--color-selected": "#414141",
    "--color-border-subtle": "#333333", "--color-border": "#454545", "--color-border-strong": "#5c5c5c",
    "--color-text": "#f0f0f0", "--color-text-muted": "#bdbdbd", "--color-text-faint": "#858585", "--color-focus": "#f0f0f0",
  },
} satisfies Record<ColorMode, Record<string, string>>;

const IDENTITY_COLORS: Record<ColorMode, readonly string[]> = {
  light: ["#6b3faf", "#007c9f", "#9c5a17", "#a13f70", "#187d65", "#315bb0", "#7a5f97", "#527b91", "#826a37", "#945e50", "#587b67", "#756795", "#b82eb8", "#27279b", "#719130", "#b82e2e", "#2e666b", "#9145a1", "#733326", "#7a1f7a", "#279b27", "#452eb8", "#6b572e", "#27449b", "#9b2730", "#b82e8a", "#737a1f", "#9b2788", "#2e476b", "#2e6b3d", "#8a2eb8", "#6b2e57"],
  dark: ["#b99af3", "#70c8e0", "#f0b16a", "#e68db7", "#75cfac", "#94acf2", "#ad97c8", "#83acbe", "#c8b077", "#c59786", "#91b7a0", "#aaa0cb", "#dd5fdd", "#7d7de3", "#bedb84", "#dd5f5f", "#a6d9dd", "#bb72ca", "#e3aba0", "#ea9aea", "#7de37d", "#745fdd", "#ddcba6", "#7d96e3", "#e37d85", "#dd5fb3", "#e3ea9a", "#e37dd2", "#a6bddd", "#a6ddb4", "#b35fdd", "#dda6cb"],
};

function rgb(hex: string): Rgb {
  return [parseInt(hex.slice(1, 3), 16), parseInt(hex.slice(3, 5), 16), parseInt(hex.slice(5, 7), 16)];
}
function hex(channels: Rgb): string {
  return `#${channels.map((channel) => Math.round(channel).toString(16).padStart(2, "0")).join("")}`;
}
function blend(foreground: string, background: string, amount: number): string {
  const [ar, ag, ab] = rgb(foreground);
  const [br, bg, bb] = rgb(background);
  return hex([ar * amount + br * (1 - amount), ag * amount + bg * (1 - amount), ab * amount + bb * (1 - amount)]);
}
function luminance(color: string): number {
  const channelLuminance = (channel: number) => {
    const value = channel / 255;
    return value <= .04045 ? value / 12.92 : ((value + .055) / 1.055) ** 2.4;
  };
  const [red, green, blue] = rgb(color);
  const r = channelLuminance(red);
  const g = channelLuminance(green);
  const b = channelLuminance(blue);
  return r * .2126 + g * .7152 + b * .0722;
}
function requiredVariable(variables: ThemeVariables, key: string): string {
  const value = variables[key];
  if (value === undefined) throw new Error(`Missing theme color: ${key}`);
  return value;
}
export function colorContrast(a: string, b: string): number {
  const first = luminance(a);
  const second = luminance(b);
  return (Math.max(first, second) + .05) / (Math.min(first, second) + .05);
}
function readable(base: string, surfaces: string[], minimum: number, toward: string): string | null {
  for (let step = 0; step <= 100; step++) {
    const color = blend(toward, base, step / 100);
    if (surfaces.every((surface) => colorContrast(color, surface) >= minimum)) return color;
  }
  return null;
}
function muted(foreground: string, background: string, surfaces: string[]): string {
  for (let step = 45; step <= 100; step++) {
    const color = blend(foreground, background, step / 100);
    if (surfaces.every((surface) => colorContrast(color, surface) >= 4.5)) return color;
  }
  return foreground;
}
function separatedSurface(foreground: string, background: string, adjacent: string, preferred: number): string {
  for (let step = Math.round(preferred * 1000); step <= 1000; step++) {
    const candidate = blend(foreground, background, step / 1000);
    if (colorContrast(candidate, adjacent) >= 1.15) return candidate;
  }
  return foreground;
}
function readableSurface(foreground: string, background: string, preferred: number): string {
  for (let step = Math.round(preferred * 1000); step >= 0; step--) {
    const candidate = blend(foreground, background, step / 1000);
    if (colorContrast(foreground, candidate) >= 4.5) return candidate;
  }
  return background;
}
function themeSeeds(theme: ThemeAppearance, mode: ColorMode) {
  const defaults = DEFAULT_THEME_COLORS[mode];
  return {
    accent: theme.accent ?? defaults.accent,
    background: theme.background ?? defaults.background,
    foreground: theme.foreground ?? defaults.foreground,
  };
}
function projectedSurfaces(theme: ThemeAppearance, mode: ColorMode): ThemeVariables {
  const { background, foreground } = themeSeeds(theme, mode);
  if (theme.background === null && theme.foreground === null && theme.contrast === 50) return { ...DEFAULT_SURFACES[mode] };

  const contrast = theme.contrast / 100;
  const mix = (amount: number) => blend(foreground, background, amount);
  const context = mix(mode === "dark" ? .025 + .02 * contrast : .025 + .025 * contrast);
  const card = mode === "dark" ? separatedSurface(foreground, background, context, .08 + .05 * contrast) : background;
  const widget = mode === "dark" ? separatedSurface(foreground, background, card, .135 + .085 * contrast) : background;
  const hover = readableSurface(foreground, background, mode === "dark" ? .20 + .08 * contrast : .075 + .05 * contrast);
  const selected = readableSurface(foreground, background, mode === "dark" ? .24 + .1 * contrast : .11 + .05 * contrast);
  const surfaces = [background, context, card, widget, hover, selected];
  const textMuted = muted(foreground, background, surfaces);
  const textFaint = mix(mode === "dark" ? .48 + .12 * contrast : .40 + .12 * contrast);
  const subtle = mode === "dark" ? context : mix(.01 + .01 * contrast);
  const border = (base: number, width: number) => mix(base + width * contrast);
  return {
    "--color-workbench": context, "--color-titlebar": context, "--color-sidebar": context,
    "--color-editor": background, "--color-panel": context, "--color-widget": widget, "--color-canvas": context,
    "--color-surface": background, "--color-surface-subtle": subtle, "--color-surface-muted": context,
    "--color-surface-strong": mix(mode === "dark" ? .17 + .07 * contrast : .08 + .06 * contrast),
    "--color-surface-raised": card,
    "--color-hover": hover,
    "--color-selected": selected,
    "--color-border-subtle": border(.07, .04), "--color-border": border(.12, .07), "--color-border-strong": border(.18, .1),
    "--color-text": foreground, "--color-text-muted": textMuted, "--color-text-faint": textFaint, "--color-focus": foreground,
  };
}

function candidateVariables(theme: ThemeAppearance, mode: ColorMode): ThemeVariables {
  const variables = projectedSurfaces(theme, mode);
  const { accent, foreground, background } = themeSeeds(theme, mode);
  const messageSurface = (light: string, dark: string) => blend(mode === "light" ? light : dark, background, mode === "light" ? .075 : .17);
  const info = blend("#668be4", background, mode === "light" ? .08 : .17);
  const claude = messageSurface("#c64545", "#ef6d6d");
  const pi = messageSurface("#c58a28", "#d4a75b");
  const opencode = messageSurface("#2f9a58", "#76ca91");
  const textSurfaces = [...["--color-editor", "--color-panel", "--color-surface-raised", "--color-widget", "--color-hover", "--color-selected"].map((key) => requiredVariable(variables, key)), info, claude, pi, opencode];
  if (theme.background !== null || theme.foreground !== null || theme.contrast !== 50) {
    variables["--color-text-muted"] = muted(foreground, background, textSurfaces);
  }
  const accentReadable = readable(accent, textSurfaces, 4.5, foreground) ?? foreground;
  const textStatus = (light: string, dark: string) => readable(mode === "light" ? light : dark, textSurfaces, 4.5, foreground) ?? foreground;
  const accentContrast = colorContrast("#000000", accent) >= colorContrast("#ffffff", accent) ? "#000000" : "#ffffff";
  const actionAccent = colorContrast(accent, background) >= 3 ? accent : accentReadable;
  const accentMix = (amount: number) => blend(actionAccent, background, amount);
  const actionSurfaces = [.07, .11, .14, .21].map(accentMix);
  const danger = textStatus("#c64545", "#ef6d6d");
  const desiredDangerSurface = mode === "light" ? "#c64545" : "#7e3737";
  const dangerSurface = mode === "light" ? desiredDangerSurface : Array.from({ length: 101 }, (_, step) => blend(foreground, desiredDangerSurface, step / 100))
    .find((candidate) => colorContrast(candidate, variables["--color-surface-raised"]) >= 3 && colorContrast("#000000", candidate) >= 4.5) ?? foreground;
  const dangerText = mode === "light" ? "#ffffff" : "#000000";
  const stageColor = (light: string, dark: string) => readable(mode === "light" ? light : dark, textSurfaces, 4.5, foreground) ?? foreground;
  const identities = Object.fromEntries(IDENTITY_COLORS[mode].map((color, index) => [
    `--color-change-identity-${index}`,
    readable(color, [variables["--color-sidebar"], variables["--color-surface-raised"]], 3, foreground) ?? foreground,
  ]));
  return {
    ...variables,
    "--color-accent": accent,
    "--color-accent-readable": accentReadable,
    "--color-accent-deep": mode === "light" ? blend("#000000", accent, .17) : blend("#000000", accent, .24),
    "--color-accent-light": blend("#ffffff", accent, mode === "light" ? .40 : .20),
    "--color-accent-contrast": accentContrast,
    "--color-danger": danger,
    "--color-danger-contrast": colorContrast("#ffffff", danger) >= colorContrast("#000000", danger) ? "#ffffff" : "#000000",
    "--color-warning": textStatus("#9a6a14", "#d4a75b"),
    "--color-success": textStatus("#2f7d50", "#76ca91"),
    "--color-info": info,
    "--color-overlay": mode === "light" ? "#0f0f0f" : "#000000",
    "--color-overlay-contrast": "#ffffff",
    "--color-project-dot": stageColor("#6b8fe8", "#86a7f7"),
    "--color-project-dialog-path": variables["--color-text-muted"],
    "--color-project-dialog-description": variables["--color-text-muted"],
    "--color-stage-current": stageColor("#4d6fbe", "#87a7ef"),
    "--color-stage-dot": stageColor("#7287ad", "#7188b6"),
    "--color-stage-deck": variables["--color-sidebar"],
    "--color-stage-deck-active": variables["--color-hover"],
    "--color-stage-deck-border": variables["--color-border"],
    "--color-stage-card-border": variables["--color-border"],
    "--color-stage-card-text": foreground,
    "--color-stage-card-muted": variables["--color-text-muted"],
    "--color-stage-deck-muted": variables["--color-text-muted"],
    "--color-session-origin": stageColor("#ad7a35", "#d5a45d"),
    "--color-agent-claude-surface": claude,
    "--color-agent-pi-surface": pi,
    "--color-agent-opencode-surface": opencode,
    ...identities,
    "--button-accent-surface": accentMix(.07),
    "--button-advance-surface": accentMix(.11),
    "--button-accent-surface-hover": accentMix(.14),
    "--button-accent-surface-pressed": accentMix(.21),
    "--button-accent-border": accentMix(.52),
    "--button-advance-border": accentMix(.67),
    "--button-accent-border-hover": accentMix(.85),
    "--button-accent-text": readable(accentMix(.55), actionSurfaces, 4.5, foreground) ?? foreground,
    "--button-accent-icon": readable(accentReadable, actionSurfaces, 3, foreground) ?? foreground,
    "--button-manage-surface": variables["--color-surface-strong"],
    "--button-manage-surface-hover": variables["--color-hover"],
    "--button-manage-surface-pressed": variables["--color-selected"],
    "--button-manage-border": variables["--color-border"],
    "--button-manage-border-hover": variables["--color-border-strong"],
    "--button-manage-text": foreground,
    "--button-assist-surface": variables["--color-selected"],
    "--button-assist-text": foreground,
    "--button-assist-icon-text": variables["--color-text-muted"],
    "--button-remove-surface": "transparent",
    "--button-remove-surface-hover": "transparent",
    "--button-remove-surface-pressed": blend(danger, background, .14),
    "--button-remove-border": "transparent",
    "--button-remove-border-hover": danger,
    "--button-remove-text": danger,
    "--button-danger-surface": dangerSurface,
    "--button-danger-surface-hover": blend(mode === "light" ? foreground : "#ffffff", dangerSurface, .07),
    "--button-danger-surface-pressed": blend(mode === "light" ? foreground : "#ffffff", dangerSurface, .12),
    "--button-danger-border": dangerSurface,
    "--button-danger-text": dangerText,
    "--button-disabled-surface": variables["--color-surface-muted"],
    "--button-disabled-border": variables["--color-border-subtle"],
    "--button-disabled-text": variables["--color-text-faint"],
  };
}

export function validateThemeColors(theme: ThemeAppearance, mode: ColorMode): ThemeColorReason | null {
  if (!theme || ![theme.accent, theme.background, theme.foreground].every((color) => color === null || typeof color === "string" && /^#[0-9a-f]{6}$/i.test(color))
    || !Number.isInteger(theme.contrast) || theme.contrast < 0 || theme.contrast > 100) return "invalid-theme";
  const variables = candidateVariables(theme, mode);
  const { foreground, background } = themeSeeds(theme, mode);
  const textSurfaces = ["--color-editor", "--color-panel", "--color-surface-raised", "--color-widget", "--color-hover", "--color-selected", "--color-info", "--color-agent-claude-surface", "--color-agent-pi-surface", "--color-agent-opencode-surface"]
    .map((key) => requiredVariable(variables, key));
  if (textSurfaces.some((surface) => colorContrast(foreground, surface) < 4.5)) return "foreground-contrast";
  if (textSurfaces.some((surface) => colorContrast(variables["--color-text-muted"], surface) < 4.5)) return "foreground-contrast";
  if (textSurfaces.some((surface) => colorContrast(requiredVariable(variables, "--color-accent-readable"), surface) < 4.5)) return "foreground-contrast";
  const pairings: Array<[string, string, number]> = [
    ...["surface", "surface-hover", "surface-pressed"].map((state) => ["--button-accent-text", `--button-accent-${state}`, 4.5] as [string, string, number]),
    ...["surface", "surface-hover", "surface-pressed"].map((state) => ["--button-manage-text", `--button-manage-${state}`, 4.5] as [string, string, number]),
    ...["surface", "surface-hover", "surface-pressed"].map((state) => ["--button-danger-text", `--button-danger-${state}`, 4.5] as [string, string, number]),
    ["--button-accent-text", "--button-advance-surface", 4.5],
    ["--button-assist-text", "--button-assist-surface", 4.5],
    ["--button-assist-icon-text", "--button-assist-surface", 4.5],
    ["--button-remove-text", "--button-remove-surface-pressed", 4.5],
    ["--color-text", "--color-info", 4.5], ["--color-text-muted", "--color-info", 4.5],
    ["--color-accent-contrast", "--color-accent", 4.5],
    ["--color-danger-contrast", "--color-danger", 4.5],
    ["--button-danger-surface", "--color-surface-raised", 3],
  ];
  if (pairings.some(([a, b, minimum]) => colorContrast(requiredVariable(variables, a), requiredVariable(variables, b)) < minimum)) return "foreground-contrast";
  for (let index = 0; index < IDENTITY_COLORS[mode].length; index++) {
    if (colorContrast(requiredVariable(variables, `--color-change-identity-${index}`), variables["--color-sidebar"]) < 3) return "foreground-contrast";
  }
  if (mode === "dark" && (luminance(foreground) <= luminance(background)
    || [["--color-editor", "--color-surface-raised"], ["--color-surface-muted", "--color-surface-raised"], ["--color-surface-raised", "--color-widget"]]
      .some(([a, b]) => a !== undefined && b !== undefined && colorContrast(requiredVariable(variables, a), requiredVariable(variables, b)) < 1.15))) return "surface-contrast";
  if (mode === "light" && luminance(foreground) >= luminance(background)) return "surface-contrast";
  if (textSurfaces.some((surface) => colorContrast(variables["--color-focus"], surface) < 3)) return "focus-contrast";
  return null;
}

export function themeColorVariables(theme: ThemeAppearance, mode: ColorMode): ThemeVariables {
  return candidateVariables(validateThemeColors(theme, mode) === null ? theme : { accent: null, background: null, foreground: null, contrast: 50 }, mode);
}

export function sidebarColorProjection(theme: ThemeAppearance, mode: ColorMode, requested: boolean): { color: string; translucent: boolean } {
  const variables = themeColorVariables(theme, mode);
  const base = variables["--color-sidebar"];
  if (!requested) return { color: base, translucent: false };
  const information = [variables["--color-text"], variables["--color-text-muted"]];
  const marks = [variables["--color-focus"], requiredVariable(variables, "--color-accent-readable"), requiredVariable(variables, "--color-danger"), requiredVariable(variables, "--color-warning"), requiredVariable(variables, "--color-stage-current"), requiredVariable(variables, "--color-project-dot"), requiredVariable(variables, "--color-session-origin"),
    ...IDENTITY_COLORS[mode].map((_, index) => requiredVariable(variables, `--color-change-identity-${index}`))];
  for (let step = 78; step < 100; step++) {
    const alpha = step / 100;
    if (["#000000", "#ffffff"].every((backdrop) => {
      const composite = blend(base, backdrop, alpha);
      return information.every((mark) => colorContrast(mark, composite) >= 4.5)
        && marks.every((mark) => colorContrast(mark, composite) >= 3);
    })) {
      const [red, green, blue] = rgb(base);
      return { color: `rgba(${red}, ${green}, ${blue}, ${alpha.toFixed(2)})`, translucent: true };
    }
  }
  return { color: base, translucent: false };
}
