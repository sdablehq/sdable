import { versionName } from "./data";
import type { ReactNode } from "react";
import { ObjectReference, type WorkItem } from "./WorkObject";
import { ProjectWork, useWork, type Work } from "./work";
import type { Destination } from "./recent";
import { MarkdownMentionRenderer, workDestination } from "../../components/ui/MarkdownMention";

export function ProjectWorkProvider({ value, children }: { value: Work | undefined; children: ReactNode }) {
  return (
    <ProjectWork.Provider value={value}>
      <MarkdownMentionRenderer.Provider value={WorkMention}>{children}</MarkdownMentionRenderer.Provider>
    </ProjectWork.Provider>
  );
}

export function workItem(work: Work, kind: Destination, id: string): WorkItem | undefined {
  const { catalog, index, zh } = work;
  if (kind === "artifact") {
    for (const trial of catalog.experiments) {
      const v = trial.versions.find((item) => item.id === id);
      if (v) return { kind, id, title: versionName(v, zh), unavailable: !v.available };
    }
    return;
  }
  const items =
    kind === "space"
      ? index.spaces
      : kind === "change"
        ? catalog.changes
        : kind === "experiment"
          ? catalog.experiments
          : catalog.conversations;
  const found = items.find((item) => item.id === id);
  return found ? { kind, id, title: found.title || (zh ? "未命名会话" : "Untitled conversation") } : undefined;
}

export function workMarkdown(item: WorkItem) {
  const label = item.title.replace(/[\r\n]+/g, " ").replace(/[\\[\]]/g, "\\$&");
  return (
    "[" +
    label +
    "](sdable-" +
    item.kind +
    ":" +
    encodeURIComponent(item.id).replaceAll("(", "%28").replaceAll(")", "%29") +
    ")"
  );
}

export function WorkMention({ href, children }: { href: string; children: ReactNode }) {
  const work = useWork();
  const match = workDestination.exec(href);
  if (!work || !match?.[2]) return <>{children}</>;
  let id: string;
  try {
    id = decodeURIComponent(match[2]);
  } catch {
    return <>{children}</>;
  }
  const item = workItem(work, match[1] as Destination, id);
  return item ? <ObjectReference item={item} /> : <>{children}</>;
}
