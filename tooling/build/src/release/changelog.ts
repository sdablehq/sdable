const versionHeading = /^##\s+\[?v?(\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?)\]?.*$/gm;

export function extractChangelogSection(content: string, version: string): string | undefined {
  versionHeading.lastIndex = 0;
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
  const lines = [`## ${version}`, "", "### 待审提交", "", ...entries.map(entry => `- ${entry}`), ""].join("\n");
  const heading = /^#\s+.*\n/.exec(content);
  if (!heading) return `${lines}\n${content}`.trimEnd() + "\n";
  const index = heading[0].length;
  return `${content.slice(0, index)}\n${lines}\n${content.slice(index)}`.trimEnd() + "\n";
}
