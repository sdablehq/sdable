import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import path from "node:path";
import { spawnSync } from "node:child_process";
import parser from "@babel/eslint-parser";
import { repositoryRoot } from "./config/test-paths.ts";

export type CommentKind = "line" | "block";
export type CommentClassification = "restatement" | "excuse" | "obsolete" | "decision";

export interface CommentToken {
  path: string;
  start: number;
  end: number;
  line: number;
  endLine: number;
  kind: CommentKind;
  text: string;
  fingerprint: string;
}

export interface CommentBaseline {
  format: 1;
  files: Record<string, string[]>;
}

const sourceExtensions = new Set([
  ".rs",
  ".ts",
  ".tsx",
  ".js",
  ".jsx",
  ".mjs",
  ".cjs",
  ".css",
  ".scss",
  ".sql",
  ".py",
  ".sh",
  ".bash",
  ".zsh",
]);

const excludedPrefixes = [
  "third-party/tilt/dist/",
];

export function normalizeComment(text: string) {
  return text
    .replace(/^\/\/[/!]?\s?/u, "")
    .replace(/^\/\*[\s*]*/u, "")
    .replace(/\*\/$/u, "")
    .replace(/^\s*--\s?/u, "")
    .replace(/^\s*#\s?/u, "")
    .split(/\r?\n/u)
    .map(line => line.replace(/^\s*\*\s?/u, "").trim())
    .join("\n")
    .trim();
}

export function commentFingerprint(text: string) {
  return createHash("sha256").update(normalizeComment(text)).digest("hex").slice(0, 20);
}

function lineAt(text: string, offset: number) {
  let line = 1;
  for (let index = 0; index < offset; index += 1) {
    if (text.charCodeAt(index) === 10) line += 1;
  }
  return line;
}

function makeToken(file: string, text: string, start: number, end: number, kind: CommentKind): CommentToken {
  const raw = text.slice(start, end);
  return {
    path: file,
    start,
    end,
    line: lineAt(text, start),
    endLine: lineAt(text, end),
    kind,
    text: normalizeComment(raw),
    fingerprint: commentFingerprint(raw),
  };
}

function scanTypeScript(file: string, text: string) {
  const result = parser.parseForESLint(text, {
    requireConfigFile: false,
    sourceType: "unambiguous",
    babelOptions: {
      babelrc: false,
      configFile: false,
      parserOpts: {
        plugins: [
          "decorators",
          "decoratorAutoAccessors",
          "explicitResourceManagement",
          "importAttributes",
          "jsx",
          "typescript",
        ],
      },
    },
  });
  return result.ast.comments.map(comment => makeToken(
    file,
    text,
    comment.range![0],
    comment.range![1],
    comment.type === "Line" ? "line" : "block",
  ));
}

function skipQuoted(text: string, index: number, quote: string, escapes: boolean, doubled = false) {
  let cursor = index + 1;
  while (cursor < text.length) {
    if (escapes && text[cursor] === "\\") {
      cursor += 2;
      continue;
    }
    if (text[cursor] === quote) {
      if (doubled && text[cursor + 1] === quote) {
        cursor += 2;
        continue;
      }
      return cursor + 1;
    }
    cursor += 1;
  }
  return text.length;
}

function scanRust(file: string, text: string) {
  const comments: CommentToken[] = [];
  let index = 0;
  while (index < text.length) {
    if (text.startsWith("//", index)) {
      const end = text.indexOf("\n", index);
      const stop = end === -1 ? text.length : end;
      comments.push(makeToken(file, text, index, stop, "line"));
      index = stop;
      continue;
    }
    if (text.startsWith("/*", index)) {
      let depth = 1;
      let cursor = index + 2;
      while (cursor < text.length && depth > 0) {
        if (text.startsWith("/*", cursor)) {
          depth += 1;
          cursor += 2;
        } else if (text.startsWith("*/", cursor)) {
          depth -= 1;
          cursor += 2;
        } else {
          cursor += 1;
        }
      }
      comments.push(makeToken(file, text, index, cursor, "block"));
      index = cursor;
      continue;
    }
    if (text[index] === "\"") {
      index = skipQuoted(text, index, "\"", true);
      continue;
    }
    if (text[index] === "'") {
      const lineEnd = text.indexOf("\n", index);
      const stop = lineEnd === -1 ? text.length : lineEnd;
      const closing = text.indexOf("'", index + 1);
      if (closing !== -1 && closing < stop) {
        index = skipQuoted(text, index, "'", true);
        continue;
      }
    }
    if ((text[index] === "r" || text[index] === "b" || text[index] === "c") && !/[A-Za-z0-9_]/u.test(text[index - 1] ?? "")) {
      let cursor = index + 1;
      if (text[cursor] === "b" || text[cursor] === "r") cursor += 1;
      let hashes = 0;
      while (text[cursor] === "#") {
        hashes += 1;
        cursor += 1;
      }
      if (text[cursor] === "\"") {
        const terminator = `"${"#".repeat(hashes)}`;
        const end = text.indexOf(terminator, cursor + 1);
        index = end === -1 ? text.length : end + terminator.length;
        continue;
      }
    }
    index += 1;
  }
  return comments;
}

function scanHashComments(file: string, text: string, allowSlashComments: boolean, allowHashComments: boolean) {
  const comments: CommentToken[] = [];
  let index = 0;
  while (index < text.length) {
    if (allowSlashComments && text.startsWith("//", index) && (index === 0 || text[index - 1] !== ":")) {
      const end = text.indexOf("\n", index);
      const stop = end === -1 ? text.length : end;
      comments.push(makeToken(file, text, index, stop, "line"));
      index = stop;
      continue;
    }
    if (text.startsWith("/*", index)) {
      const end = text.indexOf("*/", index + 2);
      const stop = end === -1 ? text.length : end + 2;
      comments.push(makeToken(file, text, index, stop, "block"));
      index = stop;
      continue;
    }
    if (text[index] === "\"" || text[index] === "'") {
      index = skipQuoted(text, index, text[index]!, true);
      continue;
    }
    if (text[index] === "`") {
      index = skipQuoted(text, index, "`", true);
      continue;
    }
    if (
      allowHashComments
      && text[index] === "#"
      && !(index === 0 && text[index + 1] === "!")
      && index > 0
      && text[index - 1] !== "\\"
      && (index === 0 || /\s/u.test(text[index - 1]!))
    ) {
      const end = text.indexOf("\n", index);
      const stop = end === -1 ? text.length : end;
      comments.push(makeToken(file, text, index, stop, "line"));
      index = stop;
      continue;
    }
    index += 1;
  }
  return comments;
}

function scanPython(file: string, text: string) {
  const comments: CommentToken[] = [];
  let index = 0;
  while (index < text.length) {
    if (text.startsWith("\"\"\"", index) || text.startsWith("'''", index)) {
      const delimiter = text.slice(index, index + 3);
      const end = text.indexOf(delimiter, index + 3);
      index = end === -1 ? text.length : end + 3;
      continue;
    }
    if (text[index] === "\"" || text[index] === "'") {
      index = skipQuoted(text, index, text[index]!, true);
      continue;
    }
    if (text[index] === "#" && (index === 0 || /\s/u.test(text[index - 1]!))) {
      const end = text.indexOf("\n", index);
      const stop = end === -1 ? text.length : end;
      comments.push(makeToken(file, text, index, stop, "line"));
      index = stop;
      continue;
    }
    index += 1;
  }
  return comments;
}

function scanSql(file: string, text: string) {
  const comments: CommentToken[] = [];
  let index = 0;
  while (index < text.length) {
    if (text.startsWith("--", index)) {
      const end = text.indexOf("\n", index);
      const stop = end === -1 ? text.length : end;
      comments.push(makeToken(file, text, index, stop, "line"));
      index = stop;
      continue;
    }
    if (text.startsWith("/*", index)) {
      const end = text.indexOf("*/", index + 2);
      const stop = end === -1 ? text.length : end + 2;
      comments.push(makeToken(file, text, index, stop, "block"));
      index = stop;
      continue;
    }
    if (text[index] === "'" || text[index] === "\"") {
      index = skipQuoted(text, index, text[index]!, false, true);
      continue;
    }
    index += 1;
  }
  return comments;
}

export function scanSourceComments(file: string, text: string) {
  if (/\.(?:[cm]?[jt]sx?)$/u.test(file)) return scanTypeScript(file, text);
  if (file.endsWith(".rs")) return scanRust(file, text);
  if (file.endsWith(".sql")) return scanSql(file, text);
  if (file.endsWith(".py")) return scanPython(file, text);
  if (/\.(?:css|scss)$/u.test(file)) return scanHashComments(file, text, file.endsWith(".scss"), false);
  if (/\.(?:sh|bash|zsh)$/u.test(file)) return scanHashComments(file, text, false, true);
  return [];
}

export function groupComments(comments: CommentToken[], text = "") {
  const grouped: CommentToken[] = [];
  for (const comment of comments) {
    const previous = grouped.at(-1);
    if (
      previous
      && previous.path === comment.path
      && previous.kind === "line"
      && comment.kind === "line"
      && comment.line <= previous.endLine + 1
      && (!text || !text.slice(previous.end, comment.start).trim())
    ) {
      previous.end = comment.end;
      previous.endLine = comment.endLine;
      previous.text = `${previous.text}\n${comment.text}`.trim();
      previous.fingerprint = commentFingerprint(previous.text);
      continue;
    }
    grouped.push({ ...comment });
  }
  return grouped;
}

export function trackedSourceFiles(root: string) {
  const result = spawnSync("git", ["ls-files", "-z", "--cached", "--others", "--exclude-standard"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr);
  return result.stdout
    .split("\0")
    .filter(Boolean)
    .filter(file => sourceExtensions.has(path.extname(file)))
    .filter(file => !excludedPrefixes.some(prefix => file.startsWith(prefix)))
    .filter(file => existsSync(path.join(root, file)))
    .sort();
}

export function scanRepository(root = repositoryRoot) {
  return trackedSourceFiles(root).flatMap(file => {
    const text = readFileSync(path.join(root, file), "utf8");
    return groupComments(scanSourceComments(file, text), text);
  });
}

export function baselineFromComments(comments: CommentToken[]): CommentBaseline {
  const files: Record<string, string[]> = {};
  for (const comment of comments) {
    (files[comment.path] ??= []).push(comment.fingerprint);
  }
  for (const fingerprints of Object.values(files)) fingerprints.sort();
  return { format: 1, files };
}

export function newComments(current: CommentToken[], baseline: CommentBaseline) {
  const additions: CommentToken[] = [];
  const groups = new Map<string, CommentToken[]>();
  for (const comment of current) {
    const group = groups.get(comment.path) ?? [];
    group.push(comment);
    groups.set(comment.path, group);
  }
  for (const [file, comments] of groups) {
    const allowed = [...(baseline.files[file] ?? [])];
    for (const comment of comments) {
      const index = allowed.indexOf(comment.fingerprint);
      if (index === -1) additions.push(comment);
      else allowed.splice(index, 1);
    }
  }
  return additions;
}

export function classifyComment(comment: CommentToken): CommentClassification {
  const text = comment.text.toLowerCase();
  if (/(eslint-disable|@ts-|prettier-ignore|vite-ignore|noqa|type:\s*ignore|(?:^|\n)safety:|todo|fixme|hack|xxx)/u.test(text)) return "excuse";
  if (/clock injection is best-effort for older engines/u.test(text)) return "excuse";
  if (/(deprecated api|obsolete implementation|removed implementation|renamed from [a-z0-9_:.-]+ to)/u.test(text)) return "obsolete";
  if (/(because|so that|must|shall|never|cannot|invariant|authority|owns?|only|prevent|avoid|preserve|fence|atomic|before|after|instead|reason|decision|guarantee)/u.test(text)) return "decision";
  return "restatement";
}

export function commentLinesRemoved(text: string, comments: CommentToken[]) {
  if (!comments.length) return 0;
  let stripped = text;
  for (const comment of [...comments].sort((left, right) => right.start - left.start)) {
    stripped = `${stripped.slice(0, comment.start)}${stripped.slice(comment.end)}`;
  }
  const nonemptyLines = (value: string) => value.split(/\r?\n/u).filter(line => line.trim()).length;
  return Math.max(0, nonemptyLines(text) - nonemptyLines(stripped));
}

export function removeCommentRanges(text: string, comments: CommentToken[]) {
  const ranges = comments
    .map(comment => ({ start: comment.start, end: comment.end }))
    .sort((left, right) => left.start - right.start);
  const lines = text.match(/[^\n]*\n|[^\n]+$/gu) ?? [];
  const result: string[] = [];
  let offset = 0;
  for (const line of lines) {
    const lineStart = offset;
    const lineEnd = offset + line.length;
    const touching = ranges.filter(range => range.start < lineEnd && range.end > lineStart);
    offset = lineEnd;
    if (!touching.length) {
      result.push(line);
      continue;
    }
    let stripped = "";
    let cursor = lineStart;
    for (const range of touching) {
      const start = Math.max(lineStart, range.start);
      const end = Math.min(lineEnd, range.end);
      stripped += text.slice(cursor, start);
      cursor = end;
    }
    stripped += text.slice(cursor, lineEnd);
    const newline = stripped.endsWith("\r\n") ? "\r\n" : stripped.endsWith("\n") ? "\n" : "";
    const body = newline ? stripped.slice(0, -newline.length) : stripped;
    const trimmed = body.trimEnd();
    if (trimmed) result.push(`${trimmed}${newline}`);
  }
  return result.join("").replace(/\n{2,}$/u, "\n");
}

function commentCounts(comments: CommentToken[]) {
  const counts = new Map<string, number>();
  for (const comment of comments) counts.set(comment.fingerprint, (counts.get(comment.fingerprint) ?? 0) + 1);
  return counts;
}

function commentsOwnedByHead(current: CommentToken[], head: CommentToken[]) {
  const counts = commentCounts(head);
  const removable: CommentToken[] = [];
  for (const comment of current) {
    const remaining = counts.get(comment.fingerprint) ?? 0;
    if (!remaining) continue;
    removable.push(comment);
    counts.set(comment.fingerprint, remaining - 1);
  }
  return removable;
}

function gitFile(root: string, file: string) {
  const result = spawnSync("git", ["show", `HEAD:${file}`], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  return result.status === 0 ? result.stdout : undefined;
}

function dirtyFiles(root: string) {
  const result = spawnSync("git", ["status", "--porcelain=v1", "-z"], {
    cwd: root,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error(result.stderr);
  return new Set(result.stdout.split("\0").filter(Boolean).map(entry => entry.slice(3)));
}

export function commentsForDeletion(root: string, file: string, current: CommentToken[], dirty: boolean) {
  if (!dirty) return current;
  const head = gitFile(root, file);
  if (head === undefined) return [];
  return commentsOwnedByHead(current, groupComments(scanSourceComments(file, head), head));
}

export function removeRepositoryComments(root = repositoryRoot) {
  const dirty = dirtyFiles(root);
  const files = trackedSourceFiles(root);
  let removed = 0;
  let filesChanged = 0;
  let deferred = 0;
  for (const file of files) {
    const fullPath = path.join(root, file);
    const text = readFileSync(fullPath, "utf8");
    const current = groupComments(scanSourceComments(file, text), text);
    const remove = commentsForDeletion(root, file, current, dirty.has(file));
    deferred += current.length - remove.length;
    if (!remove.length) continue;
    removed += commentLinesRemoved(text, remove);
    const next = removeCommentRanges(text, remove);
    if (next === text) continue;
    writeFileSync(fullPath, next);
    filesChanged += 1;
  }
  return { removed, filesChanged, deferred };
}

export function verifyRemovalAgainstHead(root = repositoryRoot) {
  const mismatches: string[] = [];
  for (const file of trackedSourceFiles(root)) {
    const head = gitFile(root, file);
    if (head === undefined) continue;
    const comments = groupComments(scanSourceComments(file, head), head);
    const expected = removeCommentRanges(head, comments);
    const current = readFileSync(path.join(root, file), "utf8");
    if (expected !== current) mismatches.push(file);
  }
  return mismatches;
}

export function rewriteRemovalFromHead(root: string, skip: ReadonlySet<string>) {
  let filesChanged = 0;
  for (const file of trackedSourceFiles(root)) {
    if (skip.has(file)) continue;
    const head = gitFile(root, file);
    if (head === undefined) continue;
    const comments = groupComments(scanSourceComments(file, head), head);
    const expected = removeCommentRanges(head, comments);
    const target = path.join(root, file);
    if (readFileSync(target, "utf8") === expected) continue;
    writeFileSync(target, expected);
    filesChanged += 1;
  }
  return filesChanged;
}

export function decisionScope(file: string) {
  if (file.startsWith("apps/desktop/host/")) return "host";
  if (file.startsWith("apps/desktop/")) return "desktop";
  if (file.startsWith("crates/sdable-core/")) return "core";
  if (file.startsWith("quality/")) return "quality";
  return "workspace";
}

const decisionAdrTitles: Record<string, { number: string; title: string; roots: string }> = {
  host: { number: "0002", title: "Host code decisions", roots: "`apps/desktop/host/`" },
  desktop: { number: "0003", title: "Desktop code decisions", roots: "`apps/desktop/` outside the Host" },
  core: { number: "0004", title: "Core code decisions", roots: "`crates/sdable-core/`" },
  quality: { number: "0005", title: "Quality code decisions", roots: "`quality/`" },
  workspace: { number: "0006", title: "Workspace tooling decisions", roots: "packages, previews, scripts, tooling and first-party third-party staging scripts" },
};

export function renderDecisionAdr(scope: string, comments: CommentToken[]) {
  const metadata = decisionAdrTitles[scope]!;
  const header = [
    `# ADR-${metadata.number}: ${metadata.title}`,
    "",
    "- Status: Accepted",
    "- Date: 2026-11-23",
    "- Supersedes: source comments in " + metadata.roots,
    "",
    "## Context",
    "",
    "Source comments mixed executable-facing reminders with non-obvious constraints. The repository now prohibits code comments, so durable decisions require a separate, reviewable owner.",
    "",
    "## Decision",
    "",
    "Preserve the non-obvious decisions below. Each entry keeps its original source location and text. Product behavior remains owned by OpenSpec; this record only preserves engineering rationale that was previously attached to code.",
    "",
    "## Consequences",
    "",
    "Code states implementation facts through types, names, tests and OpenSpec. Agents must consult this ADR when changing the referenced boundary rather than relying on removed local narration.",
    "",
    "## Migrated decisions",
    "",
  ];
  const entries = [...comments]
    .sort((left, right) => left.path.localeCompare(right.path) || left.line - right.line)
    .flatMap(comment => [
      `### \`${comment.path}:${comment.line}-${comment.endLine}\``,
      "",
      "~~~text",
      comment.text,
      "~~~",
      "",
    ]);
  return `${[...header, ...entries].join("\n").trimEnd()}\n`;
}

export function writeDecisionAdrs(root: string, comments: CommentToken[]) {
  const directory = path.join(root, "docs/adr");
  mkdirSync(directory, { recursive: true });
  const dirty = dirtyFiles(root);
  const byFile = new Map<string, CommentToken[]>();
  for (const comment of comments) {
    const fileComments = byFile.get(comment.path) ?? [];
    fileComments.push(comment);
    byFile.set(comment.path, fileComments);
  }
  const owned = [...byFile].flatMap(([file, fileComments]) => commentsForDeletion(root, file, fileComments, dirty.has(file)));
  const decisions = owned.filter(comment => classifyComment(comment) === "decision");
  for (const scope of Object.keys(decisionAdrTitles)) {
    const scoped = decisions.filter(comment => decisionScope(comment.path) === scope);
    const metadata = decisionAdrTitles[scope]!;
    writeFileSync(path.join(directory, `ADR-${metadata.number}-${scope}-code-decisions.md`), renderDecisionAdr(scope, scoped));
  }
  return decisions.length;
}

export function writeCommentAudit(root: string, comments: CommentToken[]) {
  const directory = path.join(root, ".runtime/comment-audit");
  mkdirSync(directory, { recursive: true });
  const entries = comments.map(comment => ({
    path: comment.path,
    line: comment.line,
    endLine: comment.endLine,
    kind: comment.kind,
    classification: classifyComment(comment),
    text: comment.text,
  }));
  const counts = entries.reduce<Record<string, number>>((result, entry) => {
    result[entry.classification] = (result[entry.classification] ?? 0) + 1;
    return result;
  }, {});
  writeFileSync(path.join(directory, "comments.json"), `${JSON.stringify({ format: 1, generated: "2026-11-23", counts, comments: entries }, null, 2)}\n`);
  return counts;
}

function readBaseline(file: string): CommentBaseline {
  const value = JSON.parse(readFileSync(file, "utf8")) as CommentBaseline;
  if (value.format !== 1 || !value.files || typeof value.files !== "object") throw new Error("Unsupported comment baseline");
  return value;
}

function writeBaseline(file: string, baseline: CommentBaseline) {
  writeFileSync(file, `${JSON.stringify(baseline, null, 2)}\n`);
}

export function assertNoNewComments(current: CommentToken[], baseline: CommentBaseline) {
  const additions = newComments(current, baseline);
  if (!additions.length) return;
  const locations = additions.map(comment => `${comment.path}:${comment.line}: ${comment.text}`).join("\n");
  throw new Error(`New code comments are not allowed:\n${locations}`);
}

function updateBaseline(root: string, baselineFile: string) {
  const current = scanRepository(root);
  if (!existsSync(baselineFile)) throw new Error("Comment baseline does not exist; initialize it explicitly");
  const previous = readBaseline(baselineFile);
  const additions = newComments(current, previous);
  if (additions.length) {
    const locations = additions.map(comment => `${comment.path}:${comment.line}: ${comment.text}`).join("\n");
    throw new Error(`Comment baseline may only shrink:\n${locations}`);
  }
  writeBaseline(baselineFile, baselineFromComments(current));
}

export function main(args = process.argv.slice(2), root = repositoryRoot) {
  const baselineFile = path.join(root, "quality/comment-baseline.json");
  if (args.includes("--init-baseline")) {
    writeBaseline(baselineFile, baselineFromComments(scanRepository(root)));
    return;
  }
  if (args.includes("--update-baseline")) {
    updateBaseline(root, baselineFile);
    return;
  }
  if (args.includes("--audit")) {
    const current = scanRepository(root);
    const counts = current.reduce<Record<string, number>>((result, comment) => {
      const classification = classifyComment(comment);
      result[classification] = (result[classification] ?? 0) + 1;
      return result;
    }, {});
    console.log(JSON.stringify({ total: current.length, counts }, null, 2));
    return;
  }
  if (args.includes("--write-audit")) {
    console.log(JSON.stringify(writeCommentAudit(root, scanRepository(root)), null, 2));
    return;
  }
  if (args.includes("--write-decisions")) {
    console.log(JSON.stringify({ decisions: writeDecisionAdrs(root, scanRepository(root)) }, null, 2));
    return;
  }
  if (args.includes("--remove")) {
    console.log(JSON.stringify(removeRepositoryComments(root), null, 2));
    return;
  }
  if (args.includes("--verify-removal")) {
    const mismatches = verifyRemovalAgainstHead(root);
    console.log(JSON.stringify({ mismatches: mismatches.length, files: mismatches }, null, 2));
    if (mismatches.length) process.exitCode = 1;
    return;
  }
  const current = scanRepository(root);
  assertNoNewComments(current, readBaseline(baselineFile));
}

if (import.meta.url === `file://${process.argv[1]}`) {
  try {
    main();
  } catch (failure) {
    console.error(failure instanceof Error ? failure.message : failure);
    process.exitCode = 1;
  }
}
