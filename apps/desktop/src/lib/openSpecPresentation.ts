import type { Locale } from "../i18n/locales";
import { fromMarkdown } from "mdast-util-from-markdown";

export const openSpecChineseKeywordMap = Object.freeze({
  "ADDED Requirements": "新增验收项",
  "MODIFIED Requirements": "修改验收项",
  "REMOVED Requirements": "移除验收项",
  "RENAMED Requirements": "重命名验收项",
  "New Capabilities": "新增能力",
  "Modified Capabilities": "修改能力",
  "What Changes": "变更内容",
  "Goals / Non-Goals": "目标 / 非目标",
  "Risks / Trade-offs": "风险 / 权衡",
  "Migration Plan": "迁移计划",
  "Open Questions": "待确认问题",
  Capabilities: "能力",
  Decisions: "决策",
  Context: "背景",
  Impact: "影响",
  Why: "为什么",
  SHALL: "必须",
  MUST: "必须",
  GIVEN: "前提",
  WHEN: "当",
  THEN: "则",
  AND: "并且",
} as const);

const headingPrefixMap = Object.freeze({
  "Requirement: ": "验收项：",
  "Scenario: ": "场景：",
} as const);

export function projectSpecTitleForDisplay(title: string): string {
  return title.replace(/\s+Specification$/, "");
}

function projectPlainText(value: string): string {
  return value.replace(/\b(?:SHALL|MUST|GIVEN|WHEN|THEN|AND)\b/g, (keyword) => (
    openSpecChineseKeywordMap[keyword as keyof typeof openSpecChineseKeywordMap] ?? keyword
  ));
}

function projectOutsideInlineCode(value: string): string {
  return value
    .split(/(`+[^`]*`+)/g)
    .map((segment, index) => index % 2 === 0 ? projectPlainText(segment) : segment)
    .join("");
}

function projectHeadingText(title: string): string {
  const exact = openSpecChineseKeywordMap[title as keyof typeof openSpecChineseKeywordMap];
  if (exact) return exact;
  for (const [source, projected] of Object.entries(headingPrefixMap)) {
    if (title.startsWith(source)) return `${projected}${title.slice(source.length)}`;
  }
  return title;
}

export function projectSpecHeadingText(title: string, locale: Locale): string {
  return locale === "zh-CN" ? projectHeadingText(title) : title;
}

function projectHeading(line: string): string {
  const match = /^(\s*#{1,6}\s+)(.*)$/.exec(line);
  if (!match || match[1] === undefined || match[2] === undefined) return line;
  const [, marker, title] = match;
  return `${marker}${projectHeadingText(title)}`;
}

export function projectOpenSpecMarkdownForDisplay(content: string, locale: Locale): string {
  if (locale !== "zh-CN") return content;
  const codeRanges: Array<{ start: number; end: number }> = [];
  type MarkdownNode = { type: string; position?: { start: { offset?: number | undefined }; end: { offset?: number | undefined } } | undefined; children?: readonly MarkdownNode[] };
  function collect(node: MarkdownNode) {
    if (node.type === "code" && node.position?.start.offset !== undefined && node.position.end.offset !== undefined) {
      codeRanges.push({ start: node.position.start.offset, end: node.position.end.offset });
    }
    for (const child of node.children ?? []) collect(child);
  }
  collect(fromMarkdown(content));
  let offset = 0;
  return content.replace(/[^\r\n]*(?:\r\n|\r|\n|$)/g, (part) => {
    const start = offset;
    offset += part.length;
    if (!part || codeRanges.some(range => range.start < offset && range.end > start)) return part;
    const newline = /(?:\r\n|\r|\n)$/.exec(part)?.[0] ?? "";
    const line = newline ? part.slice(0, -newline.length) : part;
    return projectOutsideInlineCode(projectHeading(line)) + newline;
  });
}
