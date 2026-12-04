import { productMaterialFromEnvironment } from "../material-inputs/product-materials.ts";
import { checkTauriBundle } from "../../tooling/build/src/check-tauri-bundle.ts";
import path from "node:path";
const bundle = path.resolve(process.argv[2] ?? (process.env.SDABLE_TEST_FROZEN_SOURCE
  ? productMaterialFromEnvironment("desktop-app").paths["Sdable.app"]!
  : path.join(process.env.CARGO_TARGET_DIR ?? "target", "release/bundle/macos/Sdable.app")));
await checkTauriBundle(bundle);
console.log(`Tauri bundle OK: ${bundle}`);
