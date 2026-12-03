import { basename } from "node:path";
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
import {
  FRONTEND_APP_CHUNK,
  FRONTEND_CHUNK_LIMIT,
  FRONTEND_MODULE_CHUNKS,
  FRONTEND_REGISTRY_CHUNK,
  FRONTEND_VENDOR_CHUNKS,
  MERMAID_PARSER_CHUNK_LIMIT,
  isMermaidParserChunk,
} from "./config/frontendChunks.ts";

let parserOnlySizeWarning = false;
const mermaidChunkSizeException: Plugin = {
  name: "sdable:mermaid-chunk-size-exception",
  apply: "build",
  generateBundle(_, bundle) {
    const oversized = Object.values(bundle).flatMap(chunk => {
      if (chunk.type !== "chunk") return [];
      const bytes = Buffer.byteLength(chunk.code);
      return bytes > FRONTEND_CHUNK_LIMIT ? [{ file: basename(chunk.fileName), bytes }] : [];
    });
    const [chunk] = oversized;
    parserOnlySizeWarning = oversized.length === 1 && chunk !== undefined
      && isMermaidParserChunk(chunk.file) && chunk.bytes <= MERMAID_PARSER_CHUNK_LIMIT;
  },
};

export default defineConfig({
  plugins: [react(), mermaidChunkSizeException],
  resolve: { conditions: ["worker", "module", "browser", "development|production"] },
  clearScreen: false,
  build: {
    chunkSizeWarningLimit: FRONTEND_CHUNK_LIMIT / 1000,
    rolldownOptions: {
      onLog(level, log, handler) {
        if (parserOnlySizeWarning && level === "warn" && log.plugin === "builtin:vite-reporter"
          && log.message.includes(`Some chunks are larger than ${FRONTEND_CHUNK_LIMIT / 1000} kB after minification.`)) return;
        handler(level, log);
      },
      preserveEntrySignatures: "allow-extension",
      output: {
        strictExecutionOrder: true,
        codeSplitting: {
          groups: [
            ...FRONTEND_VENDOR_CHUNKS,
            ...FRONTEND_MODULE_CHUNKS,
            FRONTEND_REGISTRY_CHUNK,
            FRONTEND_APP_CHUNK,
          ],
        },
      },
    },
  },
  server: {
    strictPort: true,
    watch: {
      ignored: ["**/.sdable/worktree/**", "**/.runtime/**", "**/target/**"],
    },
  },
});
