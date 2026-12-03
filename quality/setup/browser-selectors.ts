import type {} from "@vitest/browser-playwright";
import { locators, type Locator } from "vitest/browser";

declare module "vitest/browser" {
  interface LocatorSelectors {
    getBySelector(selector: string): Locator;
  }
}

locators.extend({
  getBySelector(selector: string) {
    return selector;
  },
});
