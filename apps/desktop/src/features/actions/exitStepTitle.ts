import type { Locale } from "../../i18n/locales";

const owners: Record<string, readonly [string, string]> = {
  processes: ["受管进程", "Managed processes"],
  "agent-discovery": ["Agent 可用性检查", "Check Agent availability"],
  "connector-discovery": ["Agent 连接器检查", "Check Agent connectors"],
  connections: ["Agent 连接", "Agent connections"],
  "native-release": ["核查剩余原生 Preview 控制权", "Check remaining native Preview control"],
  "process-results": ["进程结果接收", "Collect process results"],
  "host-results": ["Host 结果结算", "Finalize Host results"],
};

const projectSteps: Record<string, readonly [string, string]> = {
  inspect: ["核查并通知项目工作停止", "Check and request project stop"],
  acceptance: ["等待已有验收工作收尾", "Wait for acceptance to finish"],
  starts: ["等待已有启动工作收尾", "Wait for pending starts to finish"],
  changes: ["核查并暂停变更，保存停止结果", "Pause Changes and save stop results"],
  turns: ["核查 Agent 任务并等待回执收尾", "Check Agent turns and wait for results"],
  references: ["释放项目连接引用并保存会话结果", "Release project connections and save session results"],
  previewScope: ["核查项目 Preview 关闭范围", "Check which Preview resources need to close"],
};

export function exitStepTitle(key: string, locale: Locale, projects: readonly { id: string; name: string }[]): string | undefined {
  const chinese = locale === "zh-CN";
  const index = chinese ? 0 : 1;
  if (Object.hasOwn(owners, key)) return owners[key]![index];
  if (key.startsWith("project:")) {
    const [projectId, ...segments] = key.slice("project:".length).split("/");
    const operation = segments[0];
    if (operation) return Object.hasOwn(projectSteps, operation) ? projectSteps[operation]![index]
      : chinese ? "清理项目资源" : "Clean up project resources";
    const name = projects.find(project => project.id === projectId)?.name;
    return name ? (chinese ? `停止「${name}」中的工作` : `Stop work in “${name}”`)
      : chinese ? "停止项目中的工作" : "Stop project work";
  }
  if (key.startsWith("preview:")) return chinese ? "停止 Preview 运行资源" : "Stop Preview runtime resources";
  if (key.startsWith("native-release/")) return chinese ? "等待原生 Preview 控制权释放" : "Wait for native Preview control to be released";
  return undefined;
}
