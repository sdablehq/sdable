import path from "node:path";
import { fileURLToPath } from "node:url";
import { build } from "vite";
import react from "@vitejs/plugin-react";

const root = fileURLToPath(new URL("./", import.meta.url));
const projectRoot = path.resolve(root, "../..");

await build({
  root,
  plugins: [react()],
  build: {
    outDir: path.join(projectRoot, ".test-results/workbench"),
    emptyOutDir: true,
    sourcemap: false,
  },
});
