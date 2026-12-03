import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import { ErrorProjectionList } from "../../components/ui/ErrorProjectionList";
import { useApplicationConfiguration } from "./useApplicationConfiguration";
import type { Locale } from "../../i18n/locales";
import styles from "./ApplicationConfigurationDetails.module.scss";

export function ApplicationConfigurationDetails({ locale }: { locale: Locale }) {
  const zh = locale === "zh-CN";
  const { configuration, error } = useApplicationConfiguration(zh ? "无法读取应用配置。" : "Could not read application configuration.");
  const labels = zh ? {
    title: "应用配置", environment: "构建环境", test: "测试", production: "生产",
    tilt: "Tilt 目录", preview: "Preview 目录", updater: "App 更新来源",
    catalog: "Connector 目录包", tag: "发现标签", interval: "检查间隔（秒）", registry: "npm Registry",
    configured: "当前构建使用的只读配置。来源已配置不代表服务可用或组件已安装。",
    defaults: "注入目录配置不等于已验证候选或历史安装出处。",
    disabled: "当前构建配置已禁用 App 更新。",
  } : {
    title: "Application configuration", environment: "Build environment", test: "Test", production: "Production",
    tilt: "Tilt catalog", preview: "Preview catalog", updater: "App update source",
    catalog: "Connector catalog package", tag: "Discovery tag", interval: "Check interval (seconds)", registry: "npm Registry",
    configured: "Read-only configuration for this build. Configured sources do not indicate service availability or installed components.",
    defaults: "Injected catalog configuration is separate from verified candidates and historical installation sources.",
    disabled: "App updates are disabled by this build's configuration.",
  };
  const values: { label: string; value: string | null | undefined; description?: string }[] = [
    { label: labels.environment, value: configuration ? labels[configuration.environment] : null },
    { label: labels.tilt, value: configuration?.tiltCatalogUrl },
    { label: labels.preview, value: configuration?.previewCatalogUrl },
    { label: labels.updater, value: configuration ? configuration.updater.enabled ? configuration.updater.endpoint : labels.disabled : null },
    { label: labels.catalog, value: configuration?.connectors.catalogPackage, description: labels.defaults },
    { label: labels.tag, value: configuration?.connectors.catalogTag },
    { label: labels.interval, value: configuration?.connectors.checkIntervalSeconds.toString() },
    { label: labels.registry, value: configuration?.connectors.npmRegistry },
  ];
  return <SettingsGroup title={labels.title}>
    <p className={styles.description}>{labels.configured}</p>
    {values.map(({ label, value, description }) => <SettingsRow key={label} label={label} description={description}>
      <span className={styles.value}>{value ?? "—"}</span>
    </SettingsRow>)}
    <ErrorProjectionList errors={error ? [error] : []} compact locale={locale} />
  </SettingsGroup>;
}
