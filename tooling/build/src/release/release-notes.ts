import { createHash } from "node:crypto";
import { bilingualChangelogErrors, extractChangelogSection, promoteUnreleased } from "./changelog.ts";
import type { ReleaseUpdate } from "./updates.ts";

const sections = {
  notice: ["Important Notes", "重要提醒"],
  feature: ["New Features", "新功能"],
  improvement: ["Improvements", "体验优化"],
  fix: ["Bug Fixes", "问题修复"],
} as const;

type Category = keyof typeof sections;
type Copy = { readonly en: string; readonly zh?: string };

export interface NoteSource {
  readonly id: string;
  readonly category: Category;
  readonly text: string;
}

export interface ReleaseNotes {
  readonly highlights?: Copy;
  readonly changes: readonly (Copy & { readonly category: Category; readonly sources: readonly string[] })[];
}

export type ReleaseNotesGenerator = (input: {
  readonly product: string;
  readonly version: string;
  readonly sources: readonly NoteSource[];
}) => Promise<ReleaseNotes>;

export const conventionalNotes: ReleaseNotesGenerator = async ({ sources }) => ({
  changes: sources.map(({ id, category, text }) => ({ category, en: text, sources: [id] })),
});

function headingCategory(title: string): Category | undefined {
  if (/BREAKING CHANGES?/i.test(title)) return "notice";
  if (title === "Features") return "feature";
  if (title === "Performance Improvements") return "improvement";
  return (Object.keys(sections) as Category[]).find(key => sections[key][0] === title);
}

// Release Please has already selected commits for this product. Only a manual
// backfill (no RP candidate) supplies an uncategorized list of commit subjects.
function noteSources(section: string): NoteSource[] {
  const sources = new Map<string, NoteSource>();
  let group: Category | undefined;
  let backfill = false;
  for (const line of section.split(/\r?\n/)) {
    const heading = /^###\s+(.+)$/.exec(line)?.[1]?.trim();
    if (heading) {
      group = headingCategory(heading);
      backfill = heading === "待审提交";
      continue;
    }
    const bullet = /^[-*]\s+(.+)/.exec(line)?.[1]?.trim();
    if (!bullet) continue;
    let category = group;
    let text = bullet;
    if (backfill) {
      const match = /^(\w+)(?:\([^)]*\))?(!)?:\s+(.+)$/.exec(text);
      if (!match) continue;
      category = match[2] || match[1] === "revert" ? "notice"
        : match[1] === "feat" ? "feature" : match[1] === "fix" ? "fix"
        : match[1] === "perf" ? "improvement" : undefined;
      text = match[3] ?? "";
    }
    if (!category || !text) continue;
    const id = createHash("sha256").update(category + "\n" + text).digest("hex").slice(0, 16);
    sources.set(id, { id, category, text });
  }
  return [...sources.values()];
}

// Only reuse Release Please's own trailing commit link. Models supply ids, never URLs.
function renderGeneratedNotes(notes: ReleaseNotes, sources: readonly NoteSource[], linkSources: boolean): string {
  const links = new Map(sources.map(source => [
    source.id, source.text.match(/\(\[[a-f0-9]{7,40}\]\(https:\/\/github\.com\/[\w.-]+\/[\w.-]+\/commit\/[a-f0-9]{40}\)\)$/i)?.[0],
  ]));
  const unused = new Set(sources.map(source => source.id));
  if (!Array.isArray(notes.changes) || !notes.changes.length) throw new Error("缺少生成的发布条目");
  const bilingual = notes.changes.some(item => item.zh !== undefined) || notes.highlights?.zh !== undefined;
  const checkCopy = (copy: Copy) => {
    for (const value of bilingual ? [copy.en, copy.zh] : [copy.en]) {
      if (typeof value !== "string" || !value.trim() || /[\r\n]/.test(value)) throw new Error("发布条目须完整且为单行");
    }
  };
  if (notes.highlights) checkCopy(notes.highlights);
  for (const change of notes.changes) {
    checkCopy(change);
    if (!Object.hasOwn(sections, change.category) || !Array.isArray(change.sources) || !change.sources.length) {
      throw new Error("发布条目缺少分类或来源");
    }
    for (const id of change.sources) {
      if (!unused.delete(id)) throw new Error("发布条目来源未知或重复");
    }
  }
  if (unused.size) throw new Error("发布条目未覆盖全部输入");
  function language(locale: keyof Copy): string {
    const english = locale === "en";
    const blocks = [english ? "### English" : "### 简体中文"];
    if (notes.highlights) blocks.push(notes.highlights[locale]!);
    for (const key of Object.keys(sections) as Category[]) {
      const items = notes.changes.filter(item => item.category === key);
      if (!items.length) continue;
      const bullets = items.map(item => {
        const refs = linkSources ? item.sources.map(id => links.get(id)).filter(Boolean) : [];
        return ["-", item[locale], ...new Set(refs)].join(" ");
      });
      blocks.push("#### " + sections[key][english ? 0 : 1], bullets.join("\n"));
    }
    return blocks.join("\n\n");
  }
  return bilingual ? language("en") + "\n\n" + language("zh") : language("en");
}

export async function prepareNotesUpdate(input: {
  readonly product: string;
  readonly version: string;
  readonly targetContent: string;
  readonly update: ReleaseUpdate;
  readonly generate?: ReleaseNotesGenerator | undefined;
  readonly cacheScope?: string | undefined;
  readonly cached?: { key: string; content: string } | undefined;
}): Promise<ReleaseUpdate & { notesKey?: string | undefined }> {
  const { product, version, targetContent, update } = input;
  // Start from main on every refresh. The branch writer separately protects
  // files edited by a maintainer on the candidate branch.
  const reviewed = extractChangelogSection(targetContent, version)
    ? targetContent : promoteUnreleased(targetContent, version);
  if (reviewed) return { ...update, updater: { updateContent: () => reviewed } };
  const raw = update.updater.updateContent(targetContent);
  const section = extractChangelogSection(raw, version);
  if (!section) throw new Error(`${update.path}: 缺少 ${version} 的候选说明`);
  const sources = noteSources(section);
  const notesKey = input.cacheScope && sources.length
    ? createHash("sha256").update(JSON.stringify([input.cacheScope, product, version, sources])).digest("hex")
    : undefined;
  if (notesKey && input.cached?.key === notesKey && !bilingualChangelogErrors(input.cached.content, version).length) {
    const cached = extractChangelogSection(input.cached.content, version)!;
    return { ...update, notesKey, updater: { updateContent: () => raw.replace(section, () => cached) } };
  }
  const body = sources.length
    ? renderGeneratedNotes(await (input.generate ?? conventionalNotes)({ product, version, sources }), sources, !!input.cacheScope)
    : "### English";
  const heading = section.split("\n")[0]!;
  const result = raw.replace(section, () => heading + "\n\n" + body);
  if (notesKey && bilingualChangelogErrors(result, version).length) throw new Error("生成的双语更新说明未通过校验");
  return { ...update, notesKey, updater: { updateContent: () => result } };
}
