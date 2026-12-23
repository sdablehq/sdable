import { useEffect, useState, useRef } from "react";
import { deliveryDiscussion, type DiscussionOption } from "../../lib/projectCatalog";
import type { Change } from "../../types/change";

type Props = { change: Pick<Change, "id" | "projectId" | "revision">; zh: boolean; disabled?: boolean };
export function DeliveryDiscussion({ change: { id, projectId, revision }, zh, disabled }: Props) {
  const [option, set] = useState<DiscussionOption | null>(null);
  const [busy, pending] = useState(false);
  const [failed, error] = useState(false);
  const epoch = useRef(0);
  async function load(decision?: Pick<DiscussionOption, "source" | "enabled">) {
    const version = ++epoch.current;
    pending(true);
    error(false);
    try {
      const current = await deliveryDiscussion(projectId, id, revision, decision);
      if (version === epoch.current) set(current);
    } catch {
      if (version === epoch.current) error(true);
    } finally {
      if (version === epoch.current) pending(false);
    }
  }
  useEffect(() => {
    set(null);
    void load();
    return () => {
      epoch.current++;
    };
  }, [projectId, id, revision]);
  if (!option && !failed) return null;
  return (
    <div className="delivery-scope">
      {option && (
        <label title={option.title || option.source}>
          <input
            type="checkbox"
            checked={option.enabled}
            disabled={disabled || busy || failed}
            onChange={(e) => void load({ source: option.source, enabled: e.target.checked })}
          />
          {zh ? "让实施者参考开工前的讨论" : "Share the discussion at start with the worker"}
          {option.title && <> · {option.title}</>}
        </label>
      )}
      {option && (
        <small>
          {zh
            ? "仅截取方案来源会话最近的可见文字，最多 12 条。独立复核不读取这些对话。"
            : "Up to 12 recent visible messages from the proposal conversation. Only the worker receives this excerpt."}
        </small>
      )}
      {failed && (
        <button type="button" onClick={() => void load()}>
          {zh ? "无法确认讨论授权，重新读取" : "Could not verify discussion sharing. Retry"}
        </button>
      )}
    </div>
  );
}
