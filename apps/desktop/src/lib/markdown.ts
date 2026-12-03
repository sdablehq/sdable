function fenceStart(line: string): { marker: "`" | "~"; length: number; markdown: boolean } | null {
  const match = line.match(/^ {0,3}(`{3,}|~{3,})([^\r\n]*)$/);
  if (!match?.[1] || match[2] === undefined) return null;
  const fence = match[1];
  const info = match[2].trim();
  if (fence[0] === "`" && info.includes("`")) return null;
  return {
    marker: fence[0] as "`" | "~",
    length: fence.length,
    markdown: /^(?:markdown|md)$/i.test(info),
  };
}

function closesFence(line: string, marker: "`" | "~", minimumLength: number): boolean {
  const match = line.match(/^ {0,3}(`{3,}|~{3,})[ \t]*$/);
  return Boolean(match?.[1] && match[1][0] === marker && match[1].length >= minimumLength);
}

export function expandMarkdownDocumentFences(content: string): string {
  const lines = content.split("\n");
  const output: string[] = [];

  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index];
    if (line === undefined) break;
    const start = fenceStart(line);
    if (!start) {
      output.push(line);
      continue;
    }

    let end = index + 1;
    while (end < lines.length) {
      const candidate = lines[end];
      if (candidate === undefined || closesFence(candidate, start.marker, start.length)) break;
      end += 1;
    }
    if (end === lines.length) {
      output.push(...lines.slice(index));
      break;
    }

    if (start.markdown) output.push(...lines.slice(index + 1, end));
    else output.push(...lines.slice(index, end + 1));
    index = end;
  }

  return output.join("\n");
}

export function requirementReadingMarkdown(requirement: { content: string; scenarios: readonly string[] }, scenarioLabel: string): string {
  const scenarios = requirement.scenarios.map((source, index) =>
    /^####[ \t]+/.test(source) ? source : `#### ${scenarioLabel} ${index + 1}\n\n${source}`,
  );
  return [requirement.content, ...scenarios].join("\n\n");
}
