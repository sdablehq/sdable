import { readFileSync } from "node:fs";
import { relative } from "node:path";
import { currentSpecFiles } from "./spec-files.ts";

const protocolVersions = new Map<string, readonly string[]>([
  ["acceptance-evidence/observations", ["v1"]],
  ["agent-collaboration/connection-preparation", ["v1", "v2"]],
  ["agent-collaboration/provider-opencode", ["v1", "v2"]],
  ["agent-collaboration/provider-protocol", ["v1", "v2"]],
  ["agent-collaboration/turn-settlement", ["v1"]],
  ["project-governance/context-relationships", ["v1"]],
  ["service-runtime/control-session", ["v3"]],
]);

interface VersionPattern {
  id: string;
  source: string;
  flags: string;
  skip?: (match: RegExpMatchArray) => boolean;
}

const fieldPattern = (name: string) =>
  String.raw`\b${name}\b["']?\s*(?::|=)\s*(?:"[^"]*"|'[^']*'|[^\s,;)}\]]+)?`;

const versionPatterns: readonly VersionPattern[] = [
  { id: "currentDataVersion", source: fieldPattern("currentDataVersion"), flags: "g" },
  { id: "schemaVersion", source: fieldPattern("schemaVersion"), flags: "g" },
  { id: "user_version", source: String.raw`\buser_version\b["']?(?:\s*=\s*\d+|\s*,\s*\d+)?`, flags: "g" },
  { id: "schema-number", source: String.raw`\bschema\s+\d+\b`, flags: "gi" },
  { id: "migration-arrow", source: String.raw`\b\d+\s*(?:→|->|=>)\s*\d+\b`, flags: "g" },
  { id: "version-token", source: String.raw`(?<![A-Za-z0-9_])v\d+(?![A-Za-z0-9_])`, flags: "gi" },
  { id: "migration-step", source: String.raw`"from"\s*:\s*(?:"[^"]*"|\d+)\s*,\s*"to"\s*:\s*(?:"[^"]*"|\d+)`, flags: "g" },
  {
    id: "supported-source",
    source: String.raw`"supportedSources"\s*:\s*\[([^\]]*)\]`,
    flags: "g",
    skip: match => !(match[1] ?? "").trim(),
  },
];

export function checkSpecVersionFree(root: string) {
  const files = currentSpecFiles(root);
  const failures: { message: string }[] = [];
  for (const { id, file } of files) {
    const text = readFileSync(file, "utf8");
    for (const pattern of versionPatterns) {
      for (const match of text.matchAll(new RegExp(pattern.source, pattern.flags))) {
        if (pattern.skip?.(match)) continue;
        if (pattern.id === "version-token" && protocolVersions.get(id)?.includes(match[0].toLowerCase())) continue;
        const line = text.slice(0, match.index).split("\n").length;
        failures.push({ message: `Current Spec 出现实现版本模式：${relative(root, file)}:${line} (${pattern.id}) ${match[0]}` });
      }
    }
  }
  return { ok: failures.length === 0, files: files.length, failures };
}
