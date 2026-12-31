import { Concept } from "../../components/ui/Concept";
import { copyText } from "../../lib/clipboard";
import { workMarkdown, workItem } from "./WorkMention";
import { useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { ArrowLeftIcon, ChevronDownIcon, ChevronRightIcon, ConnectedIcon } from "../../components/ui/icons";
import { useWork, type Work } from "./work";
import { relatedWork, homeOf, type LinkedWork, type WorkItem } from "./WorkObject";

type Props = LinkedWork & {
  editMaterials?: (() => void) | undefined;
  editContext?: (() => void) | undefined;
};
type Page = "home" | "experiment" | "change" | "refs" | "history";
type Move = { kind: "experiment" | "change"; id: string; space: string; from?: string; linked: boolean };

export function WorkLinks(props: Props) {
  const work = useWork();
  const popup = usePopupContainer();
  const [opened, show] = useState(false);
  if (!work) return null;
  const label = work.zh ? "关联" : "Links";
  return (
    <Popover.Root modal={false} open={opened} onOpenChange={show}>
      <Popover.Trigger className="work-links" aria-label={label} title={label}>
        <ConnectedIcon size={15} aria-hidden="true" />
        <span>{label}</span>
        <ChevronDownIcon size={12} aria-hidden="true" />
      </Popover.Trigger>
      <Popover.Portal {...popup}>
        <Popover.Positioner className="work-links-anchor" sideOffset={6} collisionPadding={8}>
          <Popover.Popup className="work-link-list" aria-label={label}>
            {opened && (
              <Actions
                key={JSON.stringify([work.project, props.kind, props.id])}
                {...props}
                work={work}
                close={() => show(false)}
              />
            )}
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}

function Actions(props: Props & { work: Work; close: () => void }) {
  const { work, kind, id, close, editMaterials, editContext } = props;
  const { index, catalog, zh } = work;
  const [page, choose] = useState<Page>();
  const [query, search] = useState("");
  const [copyFailed, setCopyFailed] = useState(false);
  const self = workItem(work, kind, id);
  const version = props.version && workItem(work, "artifact", props.version);
  const copy = (item: WorkItem) => {
    void copyText(workMarkdown(item)).then(close, () => setCopyFailed(true));
  };
  const [busy, pending] = useState(false);
  const [failure, warn] = useState(false);
  const { home, space, source, refs, history } = relatedWork(work, props);
  const t = (cn: string, en: string) => (zh ? cn : en);
  const labels = {
    home: home ? t("移至其他空间", "Move to another space") : t("移入空间", "Move to space"),
    experiment: t("移入实验", "Move experiment here"),
    change: t("移入变更", "Move change here"),
    refs: kind === "change" ? t("查看引用的定稿", "View originals") : t("查看引用变更", "View changes using originals"),
    history: t("历史关联", "Previous links"),
  };
  const move = async ({ kind: target, id: item, ...placement }: Move) => {
    pending(true);
    warn(false);
    try {
      await work.save({ kind: "setRelation", [target]: item, ...placement });
      close();
    } catch {
      warn(true);
      work.retry();
    } finally {
      pending(false);
    }
  };
  const navigate = (item: WorkItem) => {
    close();
    work.open(item.kind, item.id);
  };
  const action = (label: string, run: () => void, more = false) => (
    <button type="button" disabled={busy} onClick={run}>
      <span>{label}</span>
      {more && <ChevronRightIcon aria-hidden="true" />}
    </button>
  );
  const sub = (key: Page) => action(labels[key], () => choose(key), true);
  if (work.error || work.spaceRead === "failed")
    return (
      <button type="button" onClick={work.retry}>
        {t("重新读取", "Reload")}
      </button>
    );
  if (work.loading || work.spaceRead === "pending") return <span role="status">{t("读取中…", "Loading…")}</span>;
  const rows: { item: WorkItem; move?: Move; caption?: string }[] = [];
  if (page === "home" && kind !== "space") {
    for (const dest of index.spaces) {
      if (!dest.archived && dest.id !== home)
        rows.push({
          item: { kind: "space", id: dest.id, title: dest.title },
          move: { kind, id, space: dest.id, linked: true, ...(home ? { from: home } : {}) },
        });
    }
  } else if (page === "change" || page === "experiment") {
    for (const item of page === "change" ? catalog.changes : catalog.experiments) {
      const from = homeOf(work, page, item.id);
      const previous = index.spaces.find((s) => s.id === from);
      if (from === id || previous?.archived) continue;
      rows.push({
        item: { kind: page, id: item.id, title: item.title },
        caption: previous ? t("移自 ", "From ") + previous.title : t("未归入空间", "No space"),
        move: { kind: page, id: item.id, space: id, linked: true, ...(from ? { from } : {}) },
      });
    }
  } else if (page) {
    for (const item of page === "refs" ? refs : history) rows.push({ item });
  }
  const filtered = rows.filter(({ item }) => item.title.toLowerCase().includes(query.trim().toLowerCase()));
  return (
    <div className="work-actions">
      {failure && (
        <p role="alert">{t("位置已变化或不可用，请重新选择。", "Location changed or unavailable. Choose again.")}</p>
      )}
      {!page ? (
        <>
          {kind !== "space" && space && (
            <button type="button" disabled={busy} onClick={() => navigate({ kind: "space", id: space.id, title: space.title })}>
              <Concept display="icon" kind="space" />
              <span>{t("所属空间", "Space")} · {space.title}</span>
            </button>
          )}
          {space?.archived ? (
            <small>{t("空间已归档，无法移动", "Archived space · read only")}</small>
          ) : kind === "space" ? (
            <>
              {sub("experiment")}
              {sub("change")}
              {work.createChange &&
                action(t("新建变更", "New change"), () => {
                  close();
                  work.createChange?.(id);
                })}
            </>
          ) : (
            <>
              {sub("home")}
              {home &&
                action(t("移出空间", "Remove from space"), () => void move({ kind, id, space: home, linked: false }))}
            </>
          )}
          {editMaterials &&
            action(refs.length ? t("编辑参考材料", "Edit references") : t("添加参考材料", "Add references"), () => {
              close();
              editMaterials();
            })}
          {editContext &&
            action(t("编辑上下文变更", "Edit context changes"), () => {
              close();
              editContext();
            })}
          {refs.length > 0 && sub("refs")}
          {source &&
            !source.unavailable &&
            action(t("查看来源会话", "View source conversation"), () => navigate(source))}
          {history.length > 0 && sub("history")}
          {self && action(t("复制对象引用", "Copy object reference"), () => copy(self))}
          {version &&
            !version.unavailable &&
            action(t("复制当前版本引用", "Copy version reference"), () => copy(version))}
          {copyFailed && <small role="alert">{t("复制失败，请重试", "Copy failed. Try again.")}</small>}
        </>
      ) : (
        <>
          <button
            type="button"
            disabled={busy}
            onClick={() => {
              choose(undefined);
              search("");
              warn(false);
            }}
          >
            <ArrowLeftIcon aria-hidden="true" />
            {labels[page]}
          </button>
          <input
            type="search"
            autoFocus
            aria-label={t("搜索名称", "Find by name")}
            placeholder={t("搜索名称", "Find by name")}
            value={query}
            onChange={(event) => search(event.target.value)}
          />
          {filtered.map(({ item, move: placement, caption }) => (
            <button
              type="button"
              key={item.kind + item.id}
              title={item.title}
              disabled={busy || item.unavailable || (!!space?.archived && !!placement)}
              onClick={() => (placement ? void move(placement) : navigate(item))}
            >
              <Concept display="icon" kind={item.kind} />
              <span>{item.title}</span>
              {caption && <small>{caption}</small>}
            </button>
          ))}
          {!filtered.length && <small>{t("没有可选项", "No matching items")}</small>}
        </>
      )}
    </div>
  );
}
