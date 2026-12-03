import { expect, type Locator } from "@playwright/test";

export function cssContrast(first: string, second: string): number {
  const channels = (value: string) => {
    const alpha = value.match(/\/\s*([\d.]+)/)?.[1]
      ?? (value.startsWith("rgba(") ? value.match(/,\s*([\d.]+)\s*\)$/)?.[1] : undefined);
    if (alpha !== undefined && Number(alpha) < 1) throw new Error(`Expected an opaque color, got ${value}`);
    const rgb = value.match(/^rgba?\((\d+(?:\.\d+)?)[, ]+\s*(\d+(?:\.\d+)?)[, ]+\s*(\d+(?:\.\d+)?)/);
    if (rgb) return rgb.slice(1, 4).map(Number);
    const srgb = value.match(/^color\(srgb\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)/);
    if (srgb) return srgb.slice(1, 4).map(part => Number(part) * 255);
    throw new Error(`Expected a computed RGB color, got ${value}`);
  };
  const luminance = (value: string) => channels(value).map(channel => channel / 255)
    .map(channel => channel <= .04045 ? channel / 12.92 : ((channel + .055) / 1.055) ** 2.4)
    .reduce((sum, channel, index) => sum + channel * ([.2126, .7152, .0722] as const)[index as 0 | 1 | 2], 0);
  const values: [number, number] = [luminance(first), luminance(second)];
  values.sort((left, right) => right - left);
  return (values[0] + .05) / (values[1] + .05);
}

export async function computedContrast(foreground: Locator, background: Locator = foreground, property: "color" | "outlineColor" = "color"): Promise<number> {
  const text = await foreground.evaluate((element, colorProperty) => getComputedStyle(element)[colorProperty], property);
  const surface = await background.evaluate(element => getComputedStyle(element).backgroundColor);
  return cssContrast(text, surface);
}

export async function expectFlatInputFocus(locator: Locator): Promise<void> {
  const style = () => locator.evaluate(element => {
    const css = getComputedStyle(element);
    return { border: css.borderColor, borderWidth: css.borderWidth, outline: css.outlineStyle, shadow: css.boxShadow };
  });
  await locator.evaluate(element => (element as HTMLElement).blur());
  const before = await style();
  await locator.focus();
  const after = await style();
  expect(after.border).toBe(before.border);
  expect(after.borderWidth).toBe(before.borderWidth);
  expect(after.outline).toBe("none");
  expect(after.shadow).toBe("none");
}
