import { ActionButton } from "../../components/ui/ActionButton";
import type { Locale } from "../../i18n/locales";
import { presentAction, useActionPresentation, useUnknownActionRequests } from "./actionPresentation";

export function UnknownActionRequests({ projectId, locale }: { projectId: string | null; locale: Locale }) {
  const pending = useUnknownActionRequests();
  const current = useActionPresentation();
  const requests = pending.filter(item => item.changeId === null && item.projectId === projectId && (item.projectId !== current?.projectId || item.commandId !== current.commandId));
  const zh = locale === "zh-CN";
  return <>{requests.map(item => {
    const label = item.readError && !item.unknown && !item.observationPending
      ? (zh ? "读取操作记录失败" : "Failed to read the operation record")
      : item.observationPending
        ? (zh ? "等待读取操作记录" : "Operation record pending")
        : (zh ? "操作结果未知" : "Operation result unknown");
    return <div role="status" key={`${item.projectId}:${item.commandId}`}>
      {label}
      <ActionButton purpose="assist" onClick={() => presentAction(item)}>{zh ? "查看结果" : "View result"}</ActionButton>
    </div>;
  })}</>;
}
