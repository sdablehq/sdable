import { useState } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { AttachIcon, CheckIcon, AddIcon } from "../../components/ui/icons";
import { useWork } from "./work";

type NodeKind = "space" | "experiment" | "change";
export function WorkLinks({ kind, id }: { kind: NodeKind; id: string }) {
  const work = useWork();
  const popup = usePopupContainer();
  const [query, search] = useState("");
  const [busy, pending] = useState(false);
  const [failure, warn] = useState(false);
  const [opened, show] = useState(false);
  if (!work) return null;
  const { index, catalog, zh, open, save } = work;
  const label = zh ? "关联" : "Links";
  const rows: { kind: NodeKind; id: string; title: string; active: boolean; locked: boolean }[] = [];
  const spaces = new Set(
    !opened || kind === "space"
      ? []
      : (kind === "experiment"
          ? catalog.experimentSpaces.filter((x) => x.experiment === id)
          : catalog.changeSpaces.filter((x) => x.change === id)
        ).map((x) => x.space),
  );
  const locked = opened && kind === "space" && index.spaces.some((s) => s.id === id && s.archived);
  if (opened && kind !== "space")
    for (const item of index.spaces) {
      const active = spaces.has(item.id);
      if (!item.archived || active)
        rows.push({ kind: "space", id: item.id, title: item.title, active, locked: item.archived });
    }
  if (opened && kind !== "experiment") {
    const linked = new Set(
      (kind === "space"
        ? catalog.experimentSpaces.filter((x) => x.space === id)
        : catalog.experimentChanges.filter((x) => x.change === id)
      ).map((x) => x.experiment),
    );
    for (const item of catalog.experiments)
      rows.push({ kind: "experiment", id: item.id, title: item.title, active: linked.has(item.id), locked });
  }
  if (opened && kind !== "change") {
    const linked = new Set(
      (kind === "space"
        ? catalog.changeSpaces.filter((x) => x.space === id)
        : catalog.experimentChanges.filter((x) => x.experiment === id)
      ).map((x) => x.change),
    );
    for (const item of catalog.changes)
      rows.push({ kind: "change", id: item.id, title: item.title, active: linked.has(item.id), locked });
  }
  const names = zh
    ? { space: "空间", experiment: "实验", change: "变更" }
    : { space: "Space", experiment: "Experiment", change: "Change" };
  const refs = !opened
    ? []
    : catalog.references.filter((r) =>
        kind === "change" ? r.change === id : kind === "experiment" && r.experiment === id,
      );
  const toggle = async (item: (typeof rows)[number]) => {
    pending(true);
    warn(false);
    try {
      await save({ kind: "setRelation", [kind]: id, [item.kind]: item.id, linked: !item.active });
    } catch {
      warn(true);
    } finally {
      pending(false);
    }
  };
  const filtered = rows
    .filter((x) => x.title.toLowerCase().includes(query.trim().toLowerCase()))
    .sort((a, b) => Number(b.active) - Number(a.active));
  return (
    <Popover.Root
      modal={false}
      open={opened}
      onOpenChange={(v) => {
        show(v);
        search("");
        warn(false);
      }}
    >
      <Popover.Trigger className="work-links" aria-label={label} title={label}>
        <AttachIcon size={15} />
        <span>{label}</span>
      </Popover.Trigger>
      <Popover.Portal {...popup}>
        <Popover.Positioner className="work-links-anchor" sideOffset={6} collisionPadding={8}>
          <Popover.Popup className="work-link-list" aria-label={label}>
            <input
              type="search"
              aria-label={zh ? "查找关联对象" : "Find related work"}
              placeholder={zh ? "搜索名称" : "Find by name"}
              value={query}
              onChange={(e) => search(e.target.value)}
            />
            {failure && <p role="alert">{zh ? "关联未更新，请重试" : "Link not updated. Try again."}</p>}
            {work.error && (
              <button type="button" onClick={work.retry}>
                {zh ? "重新读取" : "Reload"}
              </button>
            )}
            <div className="work-link-scroll">
              {!query &&
                refs.map((r) => {
                  const destination = kind === "change" ? "artifact" : "change";
                  const title =
                    kind === "change"
                      ? catalog.experiments.find((e) => e.id === r.experiment)?.versions.find((v) => v.id === r.version)
                          ?.title
                      : catalog.changes.find((c) => c.id === r.change)?.title;
                  return (
                    <div key={r.change + r.version}>
                      <small>{kind === "change" ? (zh ? "引用原稿" : "Original") : zh ? "引用方" : "Used by"}</small>
                      <button
                        type="button"
                        onClick={() => {
                          show(false);
                          open(destination, kind === "change" ? r.version : r.change);
                        }}
                      >
                        {title}
                      </button>
                    </div>
                  );
                })}
              {filtered.map((item) => {
                const action = item.active ? (zh ? "解除关联" : "Unlink") : zh ? "关联" : "Link";
                return (
                  <div key={item.kind + item.id} data-linked={item.active}>
                    <small>{names[item.kind]}</small>
                    <button
                      type="button"
                      title={item.title}
                      onClick={() => {
                        show(false);
                        open(item.kind, item.id);
                      }}
                    >
                      {item.title}
                    </button>
                    <button
                      type="button"
                      aria-label={action + " " + item.title}
                      aria-pressed={item.active}
                      title={action}
                      onClick={() => void toggle(item)}
                      disabled={busy || item.locked || work.error}
                    >
                      {item.active ? <CheckIcon /> : <AddIcon />}
                    </button>
                  </div>
                );
              })}
              {!(filtered.length || (!query && refs.length)) && !work.loading && (
                <p>{zh ? "没有匹配的工作" : "No matching work"}</p>
              )}
            </div>
          </Popover.Popup>
        </Popover.Positioner>
      </Popover.Portal>
    </Popover.Root>
  );
}
