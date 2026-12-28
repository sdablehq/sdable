const defaultRepository = "sdablehq/sdable";

const icons = new Map([
  ["New Features", "✨"], ["新功能", "✨"],
  ["Improvements", "⚡"], ["体验优化", "⚡"],
  ["Bug Fixes", "🐛"], ["问题修复", "🐛"],
  ["Important Notes", "⚠️"], ["重要提醒", "⚠️"],
]);

export function renderReleaseNotes(section: string): string {
  const content = section.replace(/^## [^\n]*\n?/, "").trim();
  const bilingual = /^### 简体中文\s*$/m.test(content);
  const body = content
    .replace(/^### (English|简体中文)[ \t]*\r?$/gm, (_, name: string) => bilingual ? "## " + name : "")
    .replace(/^#### (.+)$/gm, (_, name: string) => "### " + (icons.has(name) ? icons.get(name) + " " : "") + name)
    .trim();
  return bilingual ? "[English](#english) · [简体中文](#简体中文)\n\n" + body : body;
}

// The local delivery tool and Actions both pass the verified section as a
// string. Keep comparison data in the standard Release Please heading.
export function withComparison(section: string, version: string, previous?: string): string {
  if (!previous) return section;
  const heading = `## [${version}](https://github.com/${defaultRepository}/compare/v${previous}...v${version})`;
  return section.replace(/^## [^\n]+/, heading);
}

export function renderAppDraftBody(input: {
  readonly version: string;
  readonly commit: string;
  readonly notes: string;
  readonly assetName: string;
  readonly sha256: string;
  readonly repository?: string;
  readonly runUrl?: string;
}): string {
  const repo = "https://github.com/" + (input.repository ?? defaultRepository);
  const tag = "v" + input.version;
  const download = `${repo}/releases/download/${tag}/${encodeURIComponent(input.assetName)}`;
  const previous = /^## [^\n]*\/compare\/(v\d+\.\d+\.\d+(?:-[\w.-]+)?)\.\.\.v/.exec(input.notes)?.[1];
  return [
    `[Download for macOS · 下载 DMG (Apple Silicon)](${download})`,
    "",
    renderReleaseNotes(input.notes),
    "",
    "## Installation · 安装与升级",
    "",
    `Check for updates in Settings → About. For a first install or a version without in-app updates, open the ${input.version} DMG and drag Sdable to Applications.`,
    "",
    `可在「设置 → 关于」检查更新。首次安装或当前版本不支持应用内更新时，请打开 ${input.version} DMG，将 Sdable 拖入「应用程序」。`,
    "",
    ...(previous ? [`[Full changelog · 完整变更 (${previous} → ${tag})](${repo}/compare/${previous}...${tag})`, ""] : []),
    "<details>",
    "<summary>Download verification · 下载校验</summary>",
    "",
    `- **Installer · 安装包** [${input.assetName}](${download})`,
    "- **Signing · 签名** Signed and Apple-notarized · 已签名并通过 Apple 公证",
    "- **SHA-256** `" + input.sha256 + "`",
    `- **Source · 源码** [${input.commit.slice(0, 7)}](${repo}/tree/${input.commit})`,
    "",
    "</details>",
    "",
  ].join("\n");
}
