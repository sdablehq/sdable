import { useRef, useState } from "react";
import { WrenchRegular } from "@fluentui/react-icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { reportedOperation } from "../../lib/errorReporting";
import type { Locale } from "../../i18n/locales";
import type { AgentInteractionRequest, PermissionResponse } from "../../types/agentInteraction";
import { InteractionPanel } from "./InteractionPanel";
import { permissionOptions, permissionPresentation } from "./permissionPresentation";

type PermissionPayload = Extract<AgentInteractionRequest["payload"], { kind: "permission" }>;

export function PermissionPanel({ payload, locale, onRespond }: { payload: PermissionPayload; locale: Locale; onRespond: (response: PermissionResponse) => Promise<void> }) {
  const [busy, setBusy] = useState(false);
  const submitting = useRef(false);
  const zh = locale === "zh-CN";
  const title = zh ? "待批准" : "Awaiting approval";
  const view = permissionPresentation(payload.arguments.toolCall, payload.arguments._meta);
  const choices = permissionOptions(payload.arguments.options, payload.arguments._meta, zh);
  const labels: Record<string, string> = zh
    ? { reason: "请求理由", command: "命令", cwd: "工作目录", path: "文件路径", url: "网络目标", environment: "环境 ID", permissions: "权限范围", read: "允许读取", write: "允许写入", deny: "拒绝访问", network: "网络权限" }
    : { reason: "Reason", command: "Command", cwd: "Working directory", path: "File path", url: "Network target", environment: "Environment ID", permissions: "Permission scope", read: "Read access", write: "Write access", deny: "Denied access", network: "Network access" };
  async function respond(response: PermissionResponse) {
    if (submitting.current) return;
    submitting.current = true;
    setBusy(true);
    try { await reportedOperation(() => onRespond(response), { locale, title }); }
    catch {  }
    finally { submitting.current = false; setBusy(false); }
  }
  return <InteractionPanel title={title} busy={busy} onCancel={() => void respond({ outcome: "cancelled" })} className="permission-panel" autoFocus={false}>
    <div className="permission-card">
      <div className="permission-source"><WrenchRegular aria-hidden="true" /> <span>{view.source ?? (zh ? "来源未提供" : "Source not provided")}</span></div>
      {view.body.length ? view.body.map((value, index) => <p className="permission-body" key={index}>{value}</p>) : <p className="permission-body">{zh ? "请求正文未提供" : "Request text not provided"}</p>}
      {view.sections.length > 0 && <dl>{view.sections.map(([key, value]) => <div className="permission-detail" key={key}><dt>{labels[key]}</dt><dd>{key === "network" && zh ? (value === "enabled" ? "已启用" : "未启用") : value}</dd></div>)}</dl>}
      <details><summary>{zh ? "原始请求详情" : "Native request details"}</summary><pre>{JSON.stringify(payload.arguments, null, 2)}</pre></details>
      <ActionButton className="permission-cancel-request" purpose="assist" type="button" disabled={busy} onClick={() => void respond({ outcome: "cancelled" })}>{zh ? "取消请求 (Esc)" : "Cancel request (Esc)"}</ActionButton>
      <div className={`permission-options${choices.known ? " permission-options--normalized" : ""}`} role="group" aria-label={zh ? "原生授权选项" : "Native permission options"}>
        {choices.options.map(({option, label, description, role}) => <div key={option.optionId} className={`permission-option${role === "persistent" ? " permission-option--persistent" : ""}`}><ActionButton purpose={role === "session" ? "advance" : "assist"} type="button" disabled={busy} onClick={() => void respond({ outcome: "selected", optionId: option.optionId })}>{label}</ActionButton>{description && <small>{description}</small>}</div>)}
      </div>
    </div>
  </InteractionPanel>;
}
