import { constants, closeSync, fstatSync, openSync, readSync, realpathSync, writeFileSync } from "node:fs";
import path from "node:path";

import type { AttachmentPublisher, ReportAttachment } from "./types.ts";

export const attachmentBudget = Object.freeze({ perFile: 256 * 1024, perRun: 4 * 1024 * 1024 });

export function rejectRetiredReporterConfiguration(env = process.env) {
  const keys = Object.keys(env).filter((key) => key.startsWith("REPORTPORTAL_")).sort();
  if (keys.length) throw new Error(`ReportPortal configuration has been removed; unset ${keys.join(", ")}. No request was sent.`);
}

export function redactText(input: unknown) {
  return String(input)
    .replace(/\u001b\[[0-9;]*[A-Za-z]/g, "")
    .replace(/-----BEGIN (?:[A-Z ]*PRIVATE KEY)-----[\s\S]*?(?:-----END [A-Z ]*PRIVATE KEY-----|$)/g, "[REDACTED PRIVATE KEY]")
    .replace(/\b(?:sk-[A-Za-z0-9_-]{12,}|gh[pousr]_[A-Za-z0-9_]{12,}|github_pat_[A-Za-z0-9_]{12,})\b/g, "[REDACTED]")
    .replace(/\b(Bearer|Basic)\s+[A-Za-z0-9+/_=.~-]+/gi, "$1 [REDACTED]")
    .replace(/((?<![\w-])(?:[\x22\x27]?)(?:[\w-]{0,64}(?:api[_-]?key|token|secret|password|credential|authorization|cookie)[\w-]{0,64})(?:[\x22\x27]?)\s*[:=]\s*)(?:\x22[^\x22\n]*\x22|\x27[^\x27\n]*\x27|[^\s,;&}]+)/gi, "$1[REDACTED]")
    .replace(/(https?:\/\/)[^\s/@]+:[^\s/@]+@/g, "$1[REDACTED]@");
}

export function safeMetadata(value: unknown): unknown {
  if (typeof value === "string") return redactText(value);
  if (Array.isArray(value)) return value.map(safeMetadata);
  if (value && typeof value === "object") return Object.fromEntries(Object.entries(value).map(([key, item]) => [key, safeMetadata(item)]));
  return value;
}

export function escapeMarkdown(value: unknown) {
  return redactText(value).replace(/([\\\x60*_{}\[\]()#!|])/g, "\\$1")
    .replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");
}

function utf8Prefix(value: string, maxBytes: number) {
  let bytes = 0;
  let result = "";
  for (const character of value) {
    const size = Buffer.byteLength(character);
    if (bytes + size > maxBytes) break;
    result += character;
    bytes += size;
  }
  return result;
}

export function createReportAttachmentPublisher(output: string, limitations: string[]): AttachmentPublisher {
  let remaining = attachmentBudget.perRun;
  let index = 0;
  const published = new Map<string, ReportAttachment | null>();
  return (name, input, type = "text/plain", original = "summary.json") => {
    const key = `${name}\0${type}\0${original}\0${input}`;
    if (published.has(key)) return published.get(key)!;
    const content = type === "application/json"
      ? JSON.stringify(safeMetadata(JSON.parse(input)), null, 2)
      : redactText(input);
    const originalBytes = Buffer.byteLength(content);
    const limit = Math.min(attachmentBudget.perFile, remaining);
    let displayed = content;
    if (originalBytes > limit) {
      if (type === "application/json") {
        const summary = { truncated: true, original, originalBytes, limitBytes: limit };
        displayed = JSON.stringify(summary, null, 2);
        const previewBudget = Math.min(1024, Math.max(0, limit - Buffer.byteLength(displayed) - 32));
        if (previewBudget) {
          let preview = utf8Prefix(content, previewBudget);
          let candidate = JSON.stringify({ ...summary, preview }, null, 2);
          while (preview && Buffer.byteLength(candidate) > limit) {
            preview = preview.slice(0, Math.floor(preview.length / 2));
            candidate = JSON.stringify({ ...summary, preview }, null, 2);
          }
          if (Buffer.byteLength(candidate) <= limit) displayed = candidate;
        }
      } else {
        const suffix = `\n[附件已截断；完整内容：${original}；原始 ${originalBytes} 字节；上限 ${limit} 字节]\n`;
        displayed = utf8Prefix(content, Math.max(0, limit - Buffer.byteLength(suffix))) + suffix;
      }
      limitations.push(`${name}：Allure 附件超出报告预算；完整内容见 Run ${original}`);
    }
    if (Buffer.byteLength(displayed) > limit) {
      limitations.push(`${name}：Allure 附件预算已用尽，未发布；完整内容见 Run ${original}`);
      published.set(key, null);
      return null;
    }
    const source = `${++index}-attachment.${type === "application/json" ? "json" : "txt"}`;
    writeFileSync(path.join(output, source), displayed);
    remaining -= Buffer.byteLength(displayed);
    const attachment = { name, source, type };
    published.set(key, attachment);
    return attachment;
  };
}

export function readRunFile(directory: string, relativePath: string, maxBytes: number) {
  const root = realpathSync(directory);
  const candidate = path.resolve(root, relativePath);
  const inside = (file: string) => file.startsWith(`${root}${path.sep}`);
  if (!inside(candidate) || !inside(realpathSync(candidate))) throw new Error("Attachment is outside the Run directory");
  const fd = openSync(candidate, constants.O_RDONLY | constants.O_NOFOLLOW);
  try {
    const stat = fstatSync(fd);
    if (!stat.isFile()) throw new Error("Attachment is not a regular file");
    const buffer = Buffer.alloc(Math.min(stat.size, maxBytes));
    const count = readSync(fd, buffer, 0, buffer.length, 0);
    return { text: buffer.subarray(0, count).toString("utf8"), truncated: stat.size > count };
  } finally {
    closeSync(fd);
  }
}
