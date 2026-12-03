import type { Locale } from "../i18n/locales";
import definitions from "../../../../crates/sdable-core/src/error/catalog.json" with { type: "json" };

export const ERROR_CODES = Object.fromEntries(
  Object.entries(definitions).map(([key, descriptor]) => [key, descriptor.code]),
) as Readonly<Record<keyof typeof definitions, number>>;

export type ErrorDescriptor = {
  domain: string;
  scenario: string;
  recoverable: boolean;
  message: Record<Locale, string>;
};

export const ERROR_CATALOG: Readonly<Record<number, ErrorDescriptor>> = Object.fromEntries(
  Object.values(definitions).map(descriptor => [descriptor.code, descriptor]),
);

export function errorMessage(code: number, locale: Locale, fallback: string): string {
  return ERROR_CATALOG[code]?.message[locale] ?? fallback;
}
