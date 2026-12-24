import { Menu } from "@base-ui/react/menu";
import type { EditRoute } from "./ExplorationPage";
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { useWorkspaceOwner, useWorkspaceValue } from "../../state/workspace/useWorkspaceStore";
import type { PreviewNote } from "../../state/workspace/workspaceStore";
import { ChevronDownIcon, ConversationIcon } from "../../components/ui/icons";
import { locationHint, type Area } from "../../lib/annotations/capture";
import { captureWebArea, observeWebAreas } from "../../lib/annotations/webPreview";
import type { WorkingCopy } from "./data";
import "./experimentNotes.scss";

type Props = {
  project: string;
  space: string;
  experiment: string;
  version: WorkingCopy | undefined;
  zh: boolean;
  owner: string;
  recipient: string | undefined;
  surface: RefObject<HTMLDivElement | null>;
  canEdit: boolean;
  busy: boolean;
  onShow: () => void;
  quote: ((notes: PreviewNote[]) => void) | undefined;
  submit: (notes: PreviewNote[], kind: EditRoute["kind"]) => Promise<string | undefined>;
};
const empty: PreviewNote[] = [];

function Markers({ rows, entry, selected }: { rows: PreviewNote[]; entry: string; selected: number }) {
  const layer = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const container = layer.current;
    const surface = container?.parentElement;
    if (!container || !surface) return;
    const items = rows.flatMap(({ capture }, index) => {
      const region = container.children[index] as HTMLElement;
      const pin = region.firstElementChild as HTMLElement;
      region.hidden = pin.hidden = true;
      if (capture?.entry !== entry || !capture.anchor) return [];
      return [{ region, pin, anchor: capture.anchor }];
    });
    if (!items.length) return;
    return observeWebAreas(
      surface,
      items.map((item) => item.anchor),
      (areas) => {
        items.forEach(({ region, pin }, i) => {
          const area = areas[i];
          region.hidden = pin.hidden = !area;
          if (!area) return;
          region.style.left = area.x + "px";
          region.style.top = area.y + "px";
          region.style.width = area.width + "px";
          region.style.height = area.height + "px";
          region.dataset.box = String(area.width > 0 && area.height > 0);
        });
      },
    );
  }, [entry, rows]);
  return (
    <div className="experiment-notes__layer" ref={layer} aria-hidden="true">
      {rows.map((note, index) => (
        <span key={note.id} className="experiment-notes__region" data-selected={index === selected} hidden>
          <span className="experiment-notes__pin" hidden>
            {index + 1}
          </span>
        </span>
      ))}
    </div>
  );
}

export function useExperimentNotes({
  project,
  experiment,
  version,
  zh,
  owner,
  recipient,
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
  const batch = useWorkspaceValue(project, (state) => state.preview.annotations[key]);
  const saveFailed = useWorkspaceValue(project, (state) => state.previewSaveFailed);
  const rows = batch?.rows ?? empty;
  const open = !!batch?.open && !!rows.length;
  const change = (update: (notes: PreviewNote[]) => PreviewNote[], visible?: boolean) =>
    workspace.updatePreview(project, (state) => {
      const annotations = { ...state.annotations };
      const previous = annotations[key];
      const next = update(previous?.rows ?? []);
      if (next.length) annotations[key] = { rows: next, open: visible ?? previous?.open ?? false };
      else delete annotations[key];
      return { ...state, annotations };
    });
  const [selected, select] = useState("");
  const [failure, setFailure] = useState<{ key: string; reason: string }>();
  const error = failure?.key === key ? failure.reason : "";
  const fail = (reason: string) => setFailure({ key, reason });
  const pending = useRef(new Set<string>());
  const close = () => {
    if (open) change((list) => list, false);
  };
  useEffect(() => {
    setFailure(undefined);
  }, [key, recipient]);
  const stale = zh ? "工作区已更新，请核对并重新圈选。" : "The workspace changed. Check it and mark the area again.";
  const outdated = rows.some((note) => note.revision !== version?.revision);
  const selection = useRef<ReturnType<typeof captureWebArea> | undefined>(undefined);
  const capture = (area: Area) => {
    if (version) selection.current = captureWebArea(surface.current, version.entry, area);
  };
  const save = async (scene: string, text: string, point: PreviewNote["point"], screen: PreviewNote["screen"]) => {
    if (!canEdit || !version || outdated) return stale;
    const original = await selection.current;
    if (!original || original.entry !== version.entry) return stale;
    const item: PreviewNote = {
      id: crypto.randomUUID(),
      revision: version.revision,
      scene,
      text,
      point,
      screen,
      capture: original,
      locator: locationHint(original.anchor),
    };
    change((list) => [...list, item], true);
    select(item.id);
    fail("");
    onShow();
    return undefined;
  };
  const reference = (notes: PreviewNote[]) => {
    if (!quote || !version) return;
    close();
    quote(notes);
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
    capture,
    save,
    close,
    open,
    title: name + " · " + rows.length,
    left: !!rows.length && rows.at(-1)!.point.x > rows.at(-1)!.screen.width / 2,
    markers: open && !outdated && version && <Markers rows={rows} entry={version.entry} selected={index} />,
    toggle: !!rows.length && (
      <button
        type="button"
        aria-expanded={open}
        aria-label={name + " · " + rows.length}
        title={name}
        onClick={() => {
          if (!open) onShow();
          change((list) => list, !open);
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
                  <small title={row.locator}>
                    {!row.capture?.anchor && (zh ? "仅原始位置 · " : "Original position only · ")}
                    {row.scene}
                  </small>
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
          {saveFailed && (
            <p role="alert">
              {zh
                ? "批注未能保存到本机，请在退出应用前复制。"
                : "Could not save locally. Copy your annotations before quitting."}
            </p>
          )}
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
