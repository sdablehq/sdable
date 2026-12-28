import { versionName } from "./data";
import {
  BeakerIcon,
  CompassNorthwestIcon,
  ComposeIcon,
  ConversationIcon,
  DocumentCheckmarkIcon,
  FlagIcon,
  LayerDiagonalIcon,
} from "../../components/ui/icons";
import type { Destination } from "./recent";
import { useWork, type Work } from "./work";
import "./workObject.scss";

const icons = {
  space: LayerDiagonalIcon,
  experiment: BeakerIcon,
  artifact: DocumentCheckmarkIcon,
  change: ComposeIcon,
  conversation: ConversationIcon,
  exploration: CompassNorthwestIcon,
  initiative: FlagIcon,
};

export function ObjectIcon({ kind, size = 15 }: { kind: keyof typeof icons; size?: number }) {
  const Icon = icons[kind];
  return <Icon className="work-object-icon" size={size} aria-hidden="true" />;
}

export const ExploreIcon = ({ size = 15 }: { size?: number }) => <ObjectIcon size={size} kind="exploration" />;
export const ChangeIcon = ({ size = 15 }: { size?: number }) => <ObjectIcon size={size} kind="change" />;
export const SpaceIcon = ({ size = 15 }: { size?: number }) => <ObjectIcon size={size} kind="space" />;

export function homeOf(work: Work, kind: "experiment" | "change", id: string) {
  return kind === "change"
    ? work.catalog.changeSpaces.find((x) => x.change === id)?.space
    : work.catalog.experimentSpaces.find((x) => x.experiment === id)?.space;
}

export type WorkItem = { kind: Destination; id: string; title: string; unavailable?: boolean };
export function ObjectReference({ item }: { item: WorkItem }) {
  const work = useWork();
  const content = (
    <>
      <ObjectIcon kind={item.kind} />
      <span>{item.title}</span>
    </>
  );
  if (!work || item.unavailable) return <span className="work-reference">{content}</span>;
  return (
    <button
      type="button"
      role="link"
      className="work-reference"
      title={item.title}
      onClick={() => work.open(item.kind, item.id)}
    >
      {content}
    </button>
  );
}

export type LinkedWork = { kind: "change" | "space" | "experiment"; id: string; version?: string | undefined };
export function relatedWork(work: Work, { kind, id, version }: LinkedWork) {
  const { catalog, index, zh } = work;
  const trial = kind === "experiment" ? catalog.experiments.find((x) => x.id === id) : undefined;
  const sourceId = kind === "change" ? catalog.changeSources?.find((x) => x.change === id)?.session : trial?.source;
  const thread = sourceId && catalog.conversations.find((s) => s.id === sourceId);
  const source: WorkItem | undefined = sourceId
    ? {
        kind: "conversation",
        id: sourceId,
        unavailable: !thread,
        title: thread
          ? thread.title || (zh ? "未命名会话" : "Untitled conversation")
          : zh
            ? "会话不可用"
            : "Conversation unavailable",
      }
    : undefined;
  const home = kind === "space" ? id : homeOf(work, kind, id);
  const space = index.spaces.find((s) => s.id === home);
  const refs: WorkItem[] = [];
  const history: WorkItem[] = [];
  const add = (list: WorkItem[], k: Destination, item?: { id: string; title: string }) => {
    if (item && !list.some((x) => x.kind === k && x.id === item.id))
      list.push({ kind: k, id: item.id, title: item.title });
  };
  for (const ref of catalog.references) {
    if (kind === "change" && ref.change === id) {
      const v = catalog.experiments.find((x) => x.id === ref.experiment)?.versions.find((v) => v.id === ref.version);
      if (v) refs.push({ kind: "artifact", id: v.id, title: versionName(v, zh), unavailable: !v.available });
    } else if (kind === "experiment" && ref.experiment === id && (!version || ref.version === version)) {
      add(
        refs,
        "change",
        catalog.changes.find((x) => x.id === ref.change),
      );
    }
  }
  for (const old of catalog.priorSpaces ?? []) {
    if (old.kind === kind && old.id === id && old.space !== home)
      add(
        history,
        "space",
        index.spaces.find((s) => s.id === old.space),
      );
    if (kind === "space" && old.space === id && homeOf(work, old.kind, old.id) !== id)
      add(
        history,
        old.kind,
        (old.kind === "change" ? catalog.changes : catalog.experiments).find((x) => x.id === old.id),
      );
  }
  for (const old of catalog.experimentChanges) {
    if (kind === "change" && old.change === id)
      add(
        history,
        "experiment",
        catalog.experiments.find((x) => x.id === old.experiment),
      );
    if (kind === "experiment" && old.experiment === id)
      add(
        history,
        "change",
        catalog.changes.find((x) => x.id === old.change),
      );
  }
  return { home, space, refs, history, source };
}

export function WorkProperties(
  props: LinkedWork & { showReferences?: boolean },
) {
  const work = useWork();
  if (!work || work.loading || props.kind === "space") return null;
  const { zh } = work;
  if (work.error || work.spaceRead === "failed")
    return (
      <button type="button" onClick={work.retry}>
        {zh ? "重新读取关联" : "Reload links"}
      </button>
    );
  const { home, space, source, refs } = relatedWork(work, props);
  const change = props.kind === "change";
  return (
    <dl className="work-properties">
      <dt>{zh ? "所属空间" : "Space"}</dt>
      <dd>
        {space ? (
          <ObjectReference item={{ kind: "space", ...space }} />
        ) : home || work.spaceRead === "pending" ? (
          zh ? (
            "读取中…"
          ) : (
            "Loading…"
          )
        ) : zh ? (
          "未归入空间"
        ) : (
          "No space"
        )}
      </dd>
      {source && (
        <>
          <dt>{zh ? "来源会话" : "Source conversation"}</dt>
          <dd>
            <ObjectReference item={source} />
          </dd>
        </>
      )}
      {props.showReferences !== false && refs.length > 0 && (
        <>
          <dt>{change ? (zh ? "参考材料" : "References") : zh ? "引用变更" : "Used by"}</dt>
          <dd>{refs.map((item) => <ObjectReference key={item.id} item={item} />)}</dd>
        </>
      )}
    </dl>
  );
}
