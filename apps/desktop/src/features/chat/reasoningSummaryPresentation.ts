type OpeningTitle = { title: string; rest: string; awaitingLineBreak: boolean };

function openingTitle(text: string): OpeningTitle | null {
  const start = text.trimStart();
  const bold = /^(\*{2,3}|_{2,3})(?![*_])([^\r\n]+?)\1(?![*_])/.exec(start);
  if (bold?.[2]?.trim()) return { title: bold[2].trim(), rest: start.slice(bold[0].length), awaitingLineBreak: false };

  const heading = /^#{1,6}[ \t]+([^\r\n]+)(\r?\n|$)/.exec(start);
  const title = heading?.[1]?.replace(/[ \t]+#+[ \t]*$/, "").trim();
  if (heading && title) return { title, rest: start.slice(heading[0].length), awaitingLineBreak: !heading[2] };
  return null;
}

export function reasoningSummaryTitle(text: string, current: boolean): string | null {
  const opening = openingTitle(text);
  return opening && !(current && opening.awaitingLineBreak) ? opening.title : null;
}

export function reasoningSummaryTitleOnly(text: string): boolean {
  const opening = openingTitle(text);
  return Boolean(opening && !opening.rest.trim());
}

export function reasoningFirstSentence(text: string): string | null {
  const trimmed = text.trim();
  if (!trimmed) return null;
  const firstLine = trimmed.split(/\r?\n/).find(line => line.trim()) ?? trimmed;
  const cleaned = firstLine.replace(/^#{1,6}[ \t]+/, "").replace(/^(?:\*{1,3}|_{1,3})/, "").replace(/(?:\*{1,3}|_{1,3})$/, "").trim();
  if (!cleaned) return null;
  const sentence = /[^.!?。！？]*[.!?。！？]/.exec(cleaned)?.[0] ?? cleaned;
  return sentence.trim() || null;
}
