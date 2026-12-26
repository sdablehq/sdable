const versionHeading = /^##\s+\[?v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\]?.*$/gm;

export function extractChangelogSection(content: string, version: string): string | undefined {
  versionHeading.lastIndex = 0;
  content = content.replaceAll("\r\n", "\n");
  let start = -1;
  let startVersion: string | undefined;
  for (let match = versionHeading.exec(content); match; match = versionHeading.exec(content)) {
    if (start >= 0) {
      const section = content.slice(start, match.index).trim();
      if (startVersion === version) return section;
    }
    start = match.index;
    startVersion = match[1];
  }
  if (start < 0) return undefined;
  const section = content.slice(start).trim();
  return startVersion === version ? section : undefined;
}

export function changelogVersions(content: string): string[] {
  versionHeading.lastIndex = 0;
  const versions: string[] = [];
  for (let match = versionHeading.exec(content); match; match = versionHeading.exec(content)) {
    if (match[1]) versions.push(match[1]);
  }
  return versions;
}

export function prependChangelogSection(content: string, version: string, entries: readonly string[]): string {
  if (extractChangelogSection(content, version)) return content;
  const reviewed = promoteUnreleased(content, version);
  if (reviewed) return reviewed;
  const lines = [`## ${version}`, "", "### 待审提交", "", ...entries.map(entry => `- ${entry}`), ""].join("\n");
  const heading = /^#\s+.*\n/.exec(content);
  if (!heading) return `${lines}\n${content}`.trimEnd() + "\n";
  const index = heading[0].length;
  return `${content.slice(0, index)}\n${lines}\n${content.slice(index)}`.trimEnd() + "\n";
}

// A maintainer can write the two translations together before Release Please assigns a version.
export function promoteUnreleased(content: string, version: string): string | undefined {
  const heading = /^## Unreleased[ \t]*\r?$/m;
  if (!heading.test(content) || extractChangelogSection(content, version)) return undefined;
  return content.replace(heading, `## ${version}`);
}

export function releaseChangelogErrors(content: string, version: string, requireChinese = false): string[] {
  const section = extractChangelogSection(content, version);
  if (!section) return [`缺少 ${version} 版本段落`];
  if (changelogVersions(content).filter(entry => entry === version).length !== 1) return [`重复版本 ${version}`];
  const [heading, english, chinese, extra] = section.replaceAll("\r\n", "\n").split(/^###[ \t]+/m);
  const en = english?.slice("English\n".length).trim();
  const zh = chinese?.slice("简体中文\n".length).trim();
  const prose = (body: string) => body.replace(/^#{4,} .+$/gm, "").replace(/\[([^\]]*)\]\([^)]+\)/g, "$1");
  if (!en || !/[a-z]/i.test(prose(en))) return [`${version} 需要填写英文更新说明`];
  if (chinese === undefined && !requireChinese && english?.startsWith("English\n") && !heading?.trim().includes("\n")) {
    return [];
  }
  if (extra !== undefined || heading?.trim().includes("\n") ||
      !english?.startsWith("English\n") || !chinese?.startsWith("简体中文\n") ||
      !zh || !/\p{Script=Han}/u.test(prose(zh)) || en === zh) {
    return [`${version} 需要依次填写 ### English 和 ### 简体中文，子标题使用 ####`];
  }
  const bullets = (text: string) => text.match(/^[-*] /gm)?.length ?? 0;
  const identifiers = (text: string) => (text.match(/`[^`\n]+`|\b\d+\.\d+\.\d+\b/g) ?? []).sort().join("\n");
  return bullets(en) === bullets(zh) && identifiers(en) === identifiers(zh)
    ? [] : [`${version} 中英文条目数、版本号或代码标识不一致`];
}

export function bilingualChangelogErrors(content: string, version: string): string[] {
  return releaseChangelogErrors(content, version, true);
}
