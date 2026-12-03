import { enUS } from "./locales/en-US.ts";
import { zhCN } from "./locales/zh-CN.ts";

export type Locale = "zh-CN" | "en-US";

export const locales = {
  "zh-CN": zhCN,
  "en-US": enUS,
} as const;

type CanonicalTranslation = (typeof locales)["zh-CN"];
type LocaleShape = {
  [Key in keyof CanonicalTranslation]: CanonicalTranslation[Key] extends (...args: infer Args) => infer Result
    ? (...args: Args) => Result
    : string;
};
const localeShapeCheck: Record<Locale, LocaleShape> = locales;
void localeShapeCheck;

export type TranslationKey = keyof CanonicalTranslation;
export type Translation = LocaleShape;
