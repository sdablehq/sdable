import { readdir, stat } from "node:fs/promises";
import path from "node:path";
import process from "node:process";
import { FRONTEND_CHUNK_LIMIT, MERMAID_PARSER_CHUNK_LIMIT, isMermaidParserChunk } from "../../apps/desktop/config/frontendChunks.ts";

const assetsRoot = path.join(process.cwd(), "apps/desktop", "dist", "assets");
const requiredChunks = ["session", "change", "preview", "behavior", "project-registry"];
const files = (await readdir(assetsRoot)).filter((file) => file.endsWith(".js"));
const chunks = await Promise.all(files.map(async (file) => ({
  file,
  bytes: (await stat(path.join(assetsRoot, file))).size,
})));
const limitFor = (file: string) => isMermaidParserChunk(file) ? MERMAID_PARSER_CHUNK_LIMIT : FRONTEND_CHUNK_LIMIT;
const exceptions = chunks.filter((chunk) => chunk.bytes > FRONTEND_CHUNK_LIMIT && isMermaidParserChunk(chunk.file));
const oversized = chunks.filter((chunk) => chunk.bytes > limitFor(chunk.file));
const missing = requiredChunks.filter((name) => !chunks.some((chunk) => chunk.file.startsWith(`${name}-`)));

if (oversized.length > 0 || exceptions.length > 1 || missing.length > 0) {
  console.error("Frontend chunk contract failed:");
  for (const chunk of oversized) console.error(`- ${chunk.file} is ${(chunk.bytes / 1000).toFixed(2)} kB; maximum is ${limitFor(chunk.file) / 1000} kB`);
  if (exceptions.length > 1) console.error(`- at most one Mermaid parser chunk may exceed ${FRONTEND_CHUNK_LIMIT / 1000} kB`);
  for (const name of missing) console.error(`- required ${name} chunk was not emitted`);
  process.exitCode = 1;
} else {
  const largest = [...chunks].sort((left, right) => right.bytes - left.bytes)[0]!;
  console.log(`Frontend chunk contract OK (${chunks.length} chunks; largest ${largest.file} at ${(largest.bytes / 1000).toFixed(2)} kB).`);
}
