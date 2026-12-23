import { Menu } from "@base-ui/react/menu";
import type { EditRoute } from "./ExplorationPage";
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { PreviewNote } from "../../state/workspace/workspaceStore";
import { ChevronDownIcon, ConversationIcon } from "../../components/ui/icons";
import { formatNotes, locatePoint } from "./experimentEdit";
import type { WorkingCopy } from "./data";
import "./experimentNotes.scss";

type Props = {
  project: string;
  space: string;
  experiment: string;
  version: WorkingCopy | undefined;
  zh: boolean;
  owner: string;
  surface: RefObject<HTMLDivElement | null>;
  canEdit: boolean;
  busy: boolean;
  onShow: () => void;
  quote: ((text: string) => void) | undefined;
  submit: (notes: PreviewNote[], kind: EditRoute["kind"]) => Promise<string | undefined>;
};
const empty: PreviewNote[] = [];

// A marker is only drawn at the original viewport and scroll position, with a
// matching element under it. An unlocatable note stays readable in the list.
function Marker({ note, index, surface }: Pick<Props, "surface"> & { note: PreviewNote; index: number }) {
  const pin = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    const node = pin.current;
    const frame = surface.current?.querySelector("iframe");
    if (!node || !frame || !note.locator) return;
    let active = true;
    let located = false;
    const position = () => {
      const rect = frame.getBoundingClientRect();
      const parent = node.parentElement!.getBoundingClientRect();
      node.hidden =
        !located || !rect.width || frame.clientWidth !== note.screen.width || frame.clientHeight !== note.screen.height;
      node.style.left = rect.left - parent.left + (note.point.x * rect.width) / note.screen.width + "px";
      node.style.top = rect.top - parent.top + (note.point.y * rect.height) / note.screen.height + "px";
    };
    void locatePoint(surface.current, note.point).then((locator) => {
      if (!active) return;
      located = locator === note.locator;
      position();
    });
    const observer = new ResizeObserver(position);
    observer.observe(frame);
    observer.observe(node.parentElement!);
    return () => {
      active = false;
      observer.disconnect();
    };
  }, [surface, note]);
  return (
    <span className="experiment-notes__pin" ref={pin} hidden aria-hidden="true">
      {index + 1}
    </span>
  );
}

export function useExperimentNotes({
  project,
  experiment,
  version,
  zh,
  owner,
  surface,
  canEdit,
  busy,
  quote,
  onShow,
  submit,
}: Props) {
  const workspace = useWorkspaceOwner();
  const portal = useRef<HTMLDivElement>(null);
  const key = JSON.stringify([experiment, version?.id]);
  const rows = useWorkspaceValue(project, (state) => state.previewNotes[key] ?? empty);
  const change = (update: (notes: PreviewNote[]) => PreviewNote[]) => workspace.editPreviewNotes(project, key, update);
  const [opened, show] = useState("");
  const [selected, select] = useState("");
  const [failure, setFailure] = useState<{ key: string; reason: string }>();
  const error = failure?.key === key ? failure.reason : "";
  const fail = (reason: string) => setFailure({ key, reason });
  const pending = useRef(new Set<string>());
  const open = opened === key && !!rows.length;
  const close = () => show((active) => (active === key ? "" : active));
  useEffect(() => {
    show("");
    setFailure(undefined);
  }, [key]);
  const stale = zh ? "工作区已更新，请核对并重新圈选。" : "The workspace changed. Check it and mark the area again.";
  const outdated = rows.some((note) => note.revision !== version?.revision);
  const save = async (scene: string, text: string, point: PreviewNote["point"], screen: PreviewNote["screen"]) => {
    if (!canEdit || !version || outdated) return stale;
    const locator = await locatePoint(surface.current, point);
    const item = { id: crypto.randomUUID(), revision: version.revision, scene, text, point, screen, locator };
    change((list) => [...list, item]);
    select(item.id);
    fail("");
    onShow();
    show(key);
    return undefined;
  };
  const reference = (notes: PreviewNote[]) => {
    if (!quote || !version) return;
    close();
    quote(formatNotes(notes));
  };
  const send = async (kind: EditRoute["kind"]) => {
    if (!canEdit || outdated || pending.current.has(key) || busy || !rows.length) return;
    pending.current.add(key);
    fail("");
    try {
      const reason = await submit(rows, kind);
      if (reason) {
        fail(reason);
        return;
      }
      const sent = new Set(rows.map((row) => row.id));
      change((list) => list.filter((row) => !sent.has(row.id)));
      close();
    } finally {
      pending.current.delete(key);
    }
  };
  const index = Math.max(
    0,
    rows.findIndex((row) => row.id === selected),
  );
  const name = zh ? "批注" : "Annotations";
  return {
    save,
    close,
    open,
    title: name + " · " + rows.length,
    left: !!rows.length && rows.at(-1)!.point.x > rows.at(-1)!.screen.width / 2,
    markers: open && !outdated && rows.map((row, i) => <Marker note={row} index={i} surface={surface} key={row.id} />),
    toggle: !!rows.length && (
      <button
        type="button"
        aria-expanded={open}
        aria-label={name + " · " + rows.length}
        title={name}
        onClick={() => {
          if (!open) onShow();
          show(open ? "" : key);
        }}
      >
        <ConversationIcon aria-hidden="true" />
        <small>{rows.length}</small>
      </button>
    ),
    list: open && (
      <div
        ref={portal}
        className="experiment-notes"
        onKeyDown={(event) => {
          if (
            event.key === "Escape" &&
            !event.nativeEvent.isComposing &&
            !event.defaultPrevented &&
            !portal.current?.querySelector('[aria-expanded="true"]')
          ) {
            event.preventDefault();
            event.stopPropagation();
            close();
          }
        }}
      >
        <aside aria-label={name}>
          <ol>
            {rows.map((row, i) => (
              <li
                key={row.id}
                data-current={i === index}
                onPointerEnter={() => select(row.id)}
                onFocus={() => select(row.id)}
              >
                <button className="experiment-notes__text" type="button" onClick={() => select(row.id)}>
                  <b>{i + 1}</b>
                  <span>{row.text}</span>
                </button>
                <div>
                  <small title={row.locator}>{row.scene}</small>
                  {quote && (
                    <button type="button" onClick={() => reference([row])}>
                      {zh ? "引用" : "Quote"}
                    </button>
                  )}
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => change((list) => list.filter((item) => item.id !== row.id))}
                  >
                    {zh ? "移除" : "Remove"}
                  </button>
                </div>
              </li>
            ))}
          </ol>
          {error && <p role="alert">{error}</p>}
          {(!canEdit || outdated) && <p>{stale}</p>}
          <footer>
            {quote && rows.length > 1 && (
              <button type="button" onClick={() => reference(rows)}>
                {zh ? "引用全部" : "Quote all"}
              </button>
            )}
            {canEdit && !outdated && (
              <div className="experiment-notes__send" role="group" aria-label={zh ? "发送批注" : "Send annotations"}>
                <button
                  type="button"
                  disabled={busy}
                  aria-description={zh ? "使用新会话" : "Use a new session"}
                  title={zh ? "在新会话中处理，不带入聊天历史" : "Use a new session without chat history"}
                  onClick={() => void send("fresh")}
                >
                  {zh ? "发送" : "Send"}
                  {rows.length > 1 && (zh ? " " + rows.length + " 处" : " all " + rows.length)}
                </button>
                <Menu.Root modal={false}>
                  <Menu.Trigger
                    className="experiment-notes__arrow"
                    disabled={busy}
                    aria-label={zh ? "其他发送方式" : "More send options"}
                    title={zh ? "其他发送方式" : "More send options"}
                  >
                    <ChevronDownIcon size={14} aria-hidden="true" />
                  </Menu.Trigger>
                  <Menu.Portal container={portal}>
                    <Menu.Positioner
                      align="end"
                      side="bottom"
                      sideOffset={5}
                      collisionPadding={8}
                      className="experiment-notes__options"
                    >
                      <Menu.Popup
                        onKeyDown={(e) => {
                          if (e.key === "Escape") e.stopPropagation();
                        }}
                      >
                        <Menu.Item onClick={() => void send("conversation")}>
                          <span>{zh ? "让 " + owner + " 处理" : "Ask " + owner + " to handle it"}</span>
                          <small>{zh ? "沿用当前对话上下文" : "Use the existing conversation"}</small>
                        </Menu.Item>
                      </Menu.Popup>
                    </Menu.Positioner>
                  </Menu.Portal>
                </Menu.Root>
              </div>
            )}
          </footer>
        </aside>
      </div>
    ),
  };
}
