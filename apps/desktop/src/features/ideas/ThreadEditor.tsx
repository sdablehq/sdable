import { useId, useState } from "react";
import { Dialog, DialogCloseButton } from "../../components/ui/Dialog";
import type { Controller, Point } from "./data";

type Props = { points: Point[]; zh: boolean; store: Controller; close: (saved: boolean) => void };

export function ThreadEditor({ points, zh, store, close }: Props) {
  const title = useId();
  const [snapshot] = useState(points);
  const [draft, setDraft] = useState<Record<string, string>>({});
  const [active, setActive] = useState<string>();
  const [failed, setFailed] = useState(false);
  const numbers = new Map(snapshot.map((p, i) => [p.id, i + 1]));
  const actions = snapshot.flatMap((p) =>
    draft[p.id] !== undefined && draft[p.id] !== (p.parent ?? "")
      ? [{ kind: "reparent", point: p.id, revision: p.revision, parent: draft[p.id] || null }]
      : [],
  );
  const dismiss = () => {
    if (!store.writing) close(false);
  };
  const limit = actions.length > 64;
  const save = async () => {
    if (await store.submit({ actions })) close(true);
    else setFailed(true);
  };
  return (
    <Dialog labelledBy={title} busy={store.writing} onClose={dismiss}>
      <div className="confirmation-card idea-editor">
        <DialogCloseButton label={zh ? "关闭" : "Close"} disabled={store.writing} onClick={dismiss} />
        <h2 id={title}>{zh ? "调整关联" : "Adjust connections"}</h2>
        <fieldset disabled={store.writing}>
          {snapshot.map((p, i) => {
            const parent = draft[p.id] ?? p.parent ?? "";
            const index = numbers.get(parent);
            const options = active === p.id ? snapshot.slice(0, i) : index ? snapshot.slice(index - 1, index) : [];
            return (
              <label key={p.id} className="idea-adjust">
                <span>
                  #{i + 1}　{p.body}
                </span>
                <select
                  disabled={!i}
                  aria-label={(zh ? "调整关联 · " : "Adjust · ") + p.body}
                  value={parent}
                  onFocus={() => setActive(p.id)}
                  onPointerDown={() => setActive(p.id)}
                  onChange={(e) => setDraft({ ...draft, [p.id]: e.target.value })}
                >
                  <option value="">{zh ? "独立显示" : "Independent"}</option>
                  {options.map((prev) => (
                    <option key={prev.id} value={prev.id} title={prev.body}>
                      {zh ? "接续" : "After"} #{numbers.get(prev.id)}
                    </option>
                  ))}
                </select>
              </label>
            );
          })}
          <div className="idea-row idea-adjust-actions">
            <button onClick={() => setDraft({})}>{zh ? "重置" : "Reset"}</button>
            <button className="idea-primary" disabled={!actions.length || limit} onClick={() => void save()}>
              {zh ? "保存关联" : "Save connections"}
            </button>
          </div>
        </fieldset>
        {limit && <p role="alert">{zh ? "一次最多调整 64 条想法。" : "Adjust up to 64 ideas at once."}</p>}
        {failed && (
          <p role="alert">
            {zh ? "未能保存，请重新打开并核对最新记录。" : "Could not save. Reopen to check the latest ideas."}
          </p>
        )}
      </div>
    </Dialog>
  );
}

export function ThreadHistory({ earlier, point, zh }: { earlier: Point[]; point: Point; zh: boolean }) {
  const byId = new Map(earlier.map((p) => [p.id, p]));
  const path: Point[] = [];
  let id = point.parent;
  while (id) {
    const p = byId.get(id);
    if (!p) break;
    path.push(p);
    byId.delete(id);
    id = p.parent;
  }
  if (!path.length) return null;
  return (
    <details>
      <summary>
        {zh ? "前文" : "Earlier ideas"} · {path.length}
      </summary>
      {path.reverse().map((p) => (
        <details key={p.id}>
          <summary>{p.body}</summary>
          {p.sources.map((source, i) => (
            <blockquote key={i}>
              {source.speaker === "user" ? (zh ? "用户" : "User") : "Agent"} · {source.quote}
            </blockquote>
          ))}
        </details>
      ))}
    </details>
  );
}
