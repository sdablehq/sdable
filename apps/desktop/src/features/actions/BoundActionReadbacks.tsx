import { ActionButton } from "../../components/ui/ActionButton";
import type { Locale } from "../../i18n/locales";
import { presentAction, useActionReadbacks, type ActionOperation, type ActionReadbackState } from "./actionPresentation";

function operationLabel(operation: ActionOperation | undefined, zh: boolean): string {
  if (operation === "rework") return zh ? "返工" : "Rework";
  if (operation === "resume") return zh ? "继续运行" : "Resume";
  if (operation === "approveAndRun") return zh ? "启动运行" : "Approve and run";
  return zh ? "Change 操作" : "Change operation";
}

function stateLabel(state: ActionReadbackState, operation: string, zh: boolean): string {
  if (state === "unknown") return zh ? `${operation}结果尚未确认` : `${operation} result is not confirmed`;
  if (state === "readFailed") return zh ? `${operation}的操作记录读取失败` : `Failed to read the ${operation} operation record`;
  return zh ? `${operation}已返回，正在等待操作记录` : `${operation} returned; its operation record is still pending`;
}

export function BoundActionReadbacks({ changeId, locale }: { changeId: string; locale: Locale }) {
  const items = useActionReadbacks(changeId);
  const zh = locale === "zh-CN";
  if (!items.length) return null;
  return <section className="change-runtime-group action-readbacks" aria-label={zh ? "待确认的操作" : "Unconfirmed operations"}>
    <h3 className="change-card-detail__title">{zh ? "待确认的操作" : "Unconfirmed operations"}</h3>
    {items.map(item => <div className="action-readbacks__row" role="status" key={item.value.commandId}>
      <span>{stateLabel(item.state, operationLabel(item.value.operation, zh), zh)}</span>
      <ActionButton purpose="assist" onClick={() => presentAction(item.value)}>{zh ? "查看结果" : "View result"}</ActionButton>
    </div>)}
  </section>;
}
