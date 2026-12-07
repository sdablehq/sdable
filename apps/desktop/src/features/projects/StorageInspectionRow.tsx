import { DisclosureSummary } from "../../components/ui/Disclosure";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type { Locale, Translation } from "../../i18n/locales";
import type { StorageFinding } from "../../types/storage";

const labels = {
  "zh-CN": {
    application: "应用数据", removal: "项目移除回执", registry: "已登记项目", project: "项目",
    current: "当前格式", upgradeable: "可升级", missing: "未找到正式数据", unknown: "格式未识别", future: "版本较新",
    corrupt: "校验失败", pending: "请求待完成", unavailable: "无法完成检查",
    ready: "此范围无需处理。", empty: "尚无已登记项目。",
    upgradeProject: "打开项目时会备份数据并升级。",
    missingApp: "首次使用可从正常启动入口创建应用数据。",
    missingProject: "核对项目管理目录和原激活记录，再从项目入口重试。",
    missingRemoval: "核对应用数据库；首次启动会建立移除回执表。",
    registryUnavailable: "请先核对应用数据库和项目登记，再检查各项目。",
    resumeRemoval: "请在项目移除流程中继续原请求。",
    settleOriginal: "保留原件、备份和回执，回到原环境完成此请求。",
    unidentified: "保留原件，根据技术详情核对数据来源和创建它的 Sdable 环境。",
    resume: "从正常打开入口继续原请求。",
    newer: "保留原件，使用支持该数据版本的 Sdable。",
    blocked: "保留原件，核对技术详情中的路径及诊断，修正后重新检查。",
    objectPending: "保留原文件和回执，回到原开发环境继续这项维护请求。",
    objectCompleted: "该维护请求已完成，请保留原件，在原开发环境核对结果。",
    restored: "恢复已完成，请在原开发环境核对结果并保留回执。",
    version: "数据库版本",
  },
  "en-US": {
    application: "Application data", removal: "Project removal receipts", registry: "Registered projects", project: "Project",
    current: "Current format", upgradeable: "Upgrade available", missing: "Formal data missing", unknown: "Unrecognized format", future: "Newer version",
    corrupt: "Validation failed", pending: "Request pending", unavailable: "Inspection unavailable",
    ready: "No action required for this scope.", empty: "No projects are registered.",
    upgradeProject: "Open the project to back up and upgrade its data.",
    missingApp: "For first use, start the application normally to create its data.",
    missingProject: "Check the project management directory and original activation record, then retry opening the project.",
    missingRemoval: "Check the application database. First startup creates the removal receipts table.",
    registryUnavailable: "Check the application database and registry before inspecting individual projects.",
    resumeRemoval: "Continue the original request from project removal.",
    settleOriginal: "Preserve the original data, backup and receipt. Settle this request in its original environment.",
    unidentified: "Keep the original. Use the technical details to identify the source and the Sdable environment that created it.",
    resume: "Continue the original request through the normal opening flow.",
    newer: "Keep the original data and use a Sdable version that supports this format.",
    blocked: "Keep the original data. Check the path and diagnostic in technical details, then correct the issue and check again.",
    objectPending: "Keep the original file and receipt. Continue this maintenance request in its original development environment.",
    objectCompleted: "Maintenance completed. Keep the originals and verify the result in its original environment.",
    restored: "Restoration completed. Verify the result in its original development environment and retain the receipt.",
    version: "Database version",
  },
};

function nextStep({ status, scope }: StorageFinding, l: typeof labels[Locale]) {
  switch (status) {
    case "current": return scope === "registry" ? l.empty : l.ready;
    case "upgradeable": return l.upgradeProject;
    case "pending":
      if (scope === "project") return l.settleOriginal;
      return scope === "removal" ? l.resumeRemoval : l.resume;
    case "unknown": return l.unidentified;
    case "future": return l.newer;
    case "missing": return {application: l.missingApp, project: l.missingProject, removal: l.missingRemoval, registry: l.registryUnavailable}[scope];
    default: return l.blocked;
  }
}

function originalAction({phase}: NonNullable<StorageFinding["originalRequest"]>, l: typeof labels[Locale]) {
  switch (phase) {
    case "completed": return l.objectCompleted;
    case "prepared":
    case "published": return l.objectPending;
    case "restored": return l.restored;
    default: return l.settleOriginal;
  }
}

export function StorageInspectionRow({ finding, t, locale }: { finding: StorageFinding; t: Translation; locale: Locale }) {
  const l = labels[locale];
  return <article>
    <h3>{finding.projectName ?? l[finding.scope]}</h3>
    {finding.originalRequest ? <p>
      <strong>{finding.originalRequest.requestId} · {finding.originalRequest.phase}</strong> · {originalAction(finding.originalRequest, l)}
    </p> : <p><strong>{l[finding.status ?? "unavailable"]}</strong> · {nextStep(finding, l)}</p>}
    {finding.scope === "project" && finding.status === "pending" && finding.stores.map(store =>
      <p key={store.store}>{store.detail}</p>)}
    <details>
      <DisclosureSummary>{t.storageTechnicalDetails}</DisclosureSummary>
      <p>{finding.projectId && <>{finding.projectId} · </>}<code>{finding.path}</code></p>
      {finding.originalRequest && finding.status && <p>{l[finding.status]}</p>}
      {finding.version !== null && <p>{l.version} {finding.version}</p>}
      {finding.error && <ErrorProjection error={finding.error} compact locale={locale} />}
      {finding.stores.map(store => <div key={store.store}>
        <p>{store.store} · {store.sourceVersion ?? "—"} → {store.targetVersion} · {store.detail}</p>
        {store.diagnostics && <ErrorProjection error={store.diagnostics} compact locale={locale} />}
      </div>)}
    </details>
  </article>;
}
