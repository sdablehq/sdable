import { ActionButton } from "../../../components/ui/ActionButton";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { invoke } from "../../../lib/desktopInvoke";
import { ErrorCopyButton } from "../../../components/ui/ErrorCopyButton";
import { bytes, clock, label, type Group } from "./model";

type Usage = { bytes: number; files: number; largest: [string, number][] };
type Item = { at: number; usage?: Usage | null; error?: unknown };
const key = (g: Group) => JSON.stringify([g.project, g.attempt, g.workspace]);
const saved = new Map<string, Item>();

let measuring = false;
const listeners = new Set<() => void>();
function subscribe(listener: () => void) {
  listeners.add(listener);
  return () => {
    listeners.delete(listener);
  };
}
function publish(busy: boolean) {
  measuring = busy;
  for (const notify of listeners) notify();
}
export function WorkspaceSpace({ groups, zh }: { groups: Group[]; zh: boolean }) {
  const selected = new Map(groups.filter((g) => g.attempt && g.workspace).map((g) => [key(g), g]));
  const [query, search] = useState("");
  const [progress, setProgress] = useState<string>();
  const busy = useSyncExternalStore(subscribe, () => measuring);
  const results = saved;
  const active = useRef<symbol | null>(null);
  useEffect(
    () => () => {
      active.current = null;
    },
    [],
  );
  async function scan() {
    if (active.current || measuring) return;
    publish(true);
    const request = Symbol();
    active.current = request;
    let n = 0;
    for (const [id, group] of selected) {
      if (active.current !== request) break;
      setProgress(`${++n} / ${selected.size}`);
      let result: Item;
      try {
        const usage = await invoke<Usage | null>(
          "inspect_attempt_workspace_usage",
          { projectId: group.project, attemptId: group.attempt },
          { reportFailure: false },
        );
        result = { at: Date.now(), usage };
      } catch (error) {
        result = { at: Date.now(), error };
      }

      saved.delete(id);
      saved.set(id, result);
      if (saved.size > 256) saved.delete(saved.keys().next().value ?? "");
      if (active.current !== request) {
        publish(false);
        return;
      }
    }
    active.current = null;
    setProgress(undefined);
    publish(false);
  }
  const list = [...selected]
    .filter(([, g]) => [g.projectName, label(g), g.attempt].join(" ").toLowerCase().includes(query.trim().toLowerCase()))
    .sort(([a], [b]) => (results.get(b)?.usage?.bytes ?? -1) - (results.get(a)?.usage?.bytes ?? -1));
  const measured = list.flatMap(([id]) => results.get(id)?.usage ?? []);
  return (
    <>
      <div className="rm-controls">
        {busy && !progress && <small>{zh ? "正在完成当前读取" : "Finishing current read"}</small>}
        <input
          type="search"
          value={query}
          placeholder={zh ? "查找工作区" : "Find workspace"}
          onChange={(e) => search(e.target.value)}
        />
        <ActionButton purpose="assist"
          type="button"
          disabled={!progress && (busy || !selected.size)}
          onClick={
            progress
              ? () => {
                  active.current = null;
                  setProgress(undefined);
                }
              : () => void scan()
          }
        >
          {progress ? (zh ? "取消后续 " : "Cancel remaining ") + progress : zh ? "统计工作区" : "Measure workspaces"}
        </ActionButton>
      </div>
      <p>
        {zh
          ? "普通文件逻辑大小，排除符号链接目标。按地址分别统计，不代表可释放空间。"
          : "Logical regular file sizes per workspace, excluding symlink targets. Not reclaimable space."}
      </p>
      <h3>
        {measured.length} / {list.length} ·{" "}
        {bytes(measured.length ? measured.reduce((sum, u) => sum + u.bytes, 0) : undefined)}
      </h3>
      {list.map(([id, g]) => {
        const item = results.get(id);
        const usage = item?.usage;
        return (
          <details key={id}>
            <summary>
              {g.projectName} / {label(g)} · {item ? clock(item.at) : "—"} ·{" "}
              {usage ? bytes(usage.bytes) : item ? (zh ? "不可用" : "Unavailable") : zh ? "未统计" : "Not measured"}
            </summary>
            {item?.error != null && <ErrorCopyButton error={item.error} />}
            {usage && (
              <>
                <p>
                  {g.attempt} · {usage.files} {zh ? "个文件" : "files"}
                </p>
                {usage.largest.map(([name, n]) => (
                  <div className="rm-axis" key={name}>
                    <span>{name}</span>
                    {bytes(n)}
                  </div>
                ))}
                <small>
                  {zh ? "其他" : "Other"} · {bytes(usage.bytes - usage.largest.reduce((sum, [, n]) => sum + n, 0))}
                </small>
              </>
            )}
          </details>
        );
      })}
    </>
  );
}
