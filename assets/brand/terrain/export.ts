import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname } from "node:path";
import { renderBrand } from "./index.ts";

type Destinations = Record<keyof ReturnType<typeof renderBrand>, string>;

export function exportBrand(destinations: Destinations, check: boolean) {
  const assets = renderBrand();
  for (const name of Object.keys(assets) as (keyof Destinations)[]) {
    const target = destinations[name];
    if (check) {
      if (readFileSync(target, "utf8") !== assets[name]) throw new Error("Stale brand asset: " + target);
    } else {
      mkdirSync(dirname(target), { recursive: true });
      writeFileSync(target, assets[name]);
    }
  }
}
