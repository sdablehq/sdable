import { themeColorVariables } from "./theme-colors.ts";
export { DEFAULT_THEME_COLORS, colorContrast, sidebarColorProjection, themeColorVariables, validateThemeColors } from "./theme-colors.ts";
export type { ThemeColorReason } from "./theme-colors.ts";

export type ColorMode = "light" | "dark";
export type FontChoice = "system" | "sans" | "serif" | "mono";
export type FontWeight = 400 | 500 | 600;
export type ThemeAppearance = {
  accent: string | null;
  background: string | null;
  foreground: string | null;
  contrast: number;
};
export type AppearanceValues = {
  light: ThemeAppearance;
  dark: ThemeAppearance;
  uiSize: number;
  codeSize: number;
  uiFont: FontChoice;
  contentFont: FontChoice | "inherit";
  codeFont: "system" | "menlo" | "consolas";
  uiWeight: FontWeight;
  contentWeight: FontWeight;
  codeWeight: FontWeight;
};
export type Appearance = AppearanceValues & {
  translucentSidebar: boolean;
  pointerCursor: boolean;
  reducedMotion: "system" | "on" | "off";
  fontSmoothing: boolean;
};

export function defaultTheme(): ThemeAppearance {
  return { accent: null, background: null, foreground: null, contrast: 50 };
}
function defaultValues(): AppearanceValues {
  return { light: defaultTheme(), dark: defaultTheme(), uiSize: 14, codeSize: 12, uiFont: "system", contentFont: "inherit", codeFont: "system", uiWeight: 400, contentWeight: 400, codeWeight: 400 };
}
export function defaultAppearance(): Appearance {
  return { ...defaultValues(), translucentSidebar: false, pointerCursor: true, reducedMotion: "system", fontSmoothing: true };
}

function object(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function keysMatch(value: Record<string, unknown>, baseline: object) {
  return Object.keys(value).length === Object.keys(baseline).length && Object.keys(value).every((key) => Object.prototype.hasOwnProperty.call(baseline, key));
}
export function validSize(value: unknown): value is number {
  return typeof value === "number" && Number.isInteger(value) && value >= 10 && value <= 24;
}
export function validTheme(value: unknown): value is ThemeAppearance {
  if (!object(value) || !keysMatch(value, defaultTheme())) return false;
  return [value.accent, value.background, value.foreground].every((color) => color === null || (typeof color === "string" && /^#[0-9a-f]{6}$/i.test(color)))
    && typeof value.contrast === "number" && Number.isInteger(value.contrast) && value.contrast >= 0 && value.contrast <= 100;
}
function validValues(value: Record<string, unknown>): boolean {
  return validTheme(value.light) && validTheme(value.dark) && validSize(value.uiSize) && validSize(value.codeSize)
    && ["system", "sans", "serif", "mono"].includes(value.uiFont as string)
    && ["inherit", "system", "sans", "serif", "mono"].includes(value.contentFont as string)
    && ["system", "menlo", "consolas"].includes(value.codeFont as string)
    && [value.uiWeight, value.contentWeight, value.codeWeight].every((weight) => [400, 500, 600].includes(weight as number));
}
export function validAppearance(value: unknown): value is Appearance {
  return object(value) && keysMatch(value, defaultAppearance()) && validValues(value)
    && typeof value.translucentSidebar === "boolean" && typeof value.pointerCursor === "boolean"
    && ["system", "on", "off"].includes(value.reducedMotion as string) && typeof value.fontSmoothing === "boolean";
}
export function importTheme(source: string): ThemeAppearance {
  const value: unknown = JSON.parse(source);
  if (!validTheme(value)) throw new Error("Invalid Sdable theme");
  return value;
}

const fonts = {
  system: '-apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif',
  sans: 'Arial, "Helvetica Neue", sans-serif',
  serif: 'Georgia, "Songti SC", serif',
  mono: '"SFMono-Regular", ui-monospace, Menlo, Monaco, Consolas, monospace',
};
const codeFonts = { system: fonts.mono, menlo: 'Menlo, Monaco, monospace', consolas: 'Consolas, "Liberation Mono", monospace' };

export function appearanceVariables(value: AppearanceValues, mode: ColorMode): Record<string, string> {
  const variables: Record<string, string> = {
    "--appearance-ui-size": `${value.uiSize}px`,
    "--appearance-code-size": `${value.codeSize}px`,
    "--font-family-sans": fonts[value.uiFont],
    "--font-family-content": value.contentFont === "inherit" ? "var(--font-family-sans)" : fonts[value.contentFont],
    "--font-family-code": codeFonts[value.codeFont],
    "--font-weight-ui": String(value.uiWeight),
    "--font-weight-content": String(value.contentWeight === 400 ? 450 : value.contentWeight),
    "--font-weight-code": String(value.codeWeight),
  };
  return { ...variables, ...themeColorVariables(value[mode], mode) };
}
