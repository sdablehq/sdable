import { OperationDiagnostics } from "../actions/OperationDiagnostics";
import { CrashReports } from "../actions/CrashReports";
import { SettingsGroup, SettingsRow } from "./SettingsGroup";
import { AppUpdatePanel } from "./AppUpdatePanel";
import { ApplicationConfigurationDetails } from "./ApplicationConfigurationDetails";
import type { Locale } from "../../i18n/locales";
import { getVersion } from "@tauri-apps/api/app";
import { reportedOperation } from "../../lib/errorReporting";
import { useEffect, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { StorageMaintenance } from "../projects/StorageMaintenance";
import type { Translation } from "../../i18n/locales";
import styles from "./AboutSettingsPanel.module.scss";

type AboutSettingsPanelProps = {
  t: Translation;
  locale: Locale;
};

export function AboutSettingsPanel({ t, locale }: AboutSettingsPanelProps) {
  const [appVersion, setAppVersion] = useState<string | null>(null);
  const [maintenanceOpen, setMaintenanceOpen] = useState(false);

  useEffect(() => {
    let active = true;
    void reportedOperation(getVersion)
      .then((version) => {
        if (active) setAppVersion(version);
      })
      .catch(() => {
        if (active) setAppVersion("");
      });
    return () => {
      active = false;
    };
  }, []);

  return <div className={styles.panel}>
    <SettingsGroup title={t.appName}>
      <SettingsRow label={t.version}><span className={styles.version}>{appVersion === null ? "—" : appVersion || t.notAvailable}</span></SettingsRow>
      <AppUpdatePanel locale={locale} />
    </SettingsGroup>
    <SettingsGroup title={locale === "zh-CN" ? "本机诊断" : "Local diagnostics"}>
      <SettingsRow label={locale === "zh-CN" ? "运行诊断" : "Run diagnostics"}
        description={locale === "zh-CN" ? "查找操作耗时、失败阶段和错误编号。" : "Find timings, failed stages and error IDs."}>
        <OperationDiagnostics locale={locale} />
      </SettingsRow>
      <SettingsRow label={locale === "zh-CN" ? "异常报告" : "Incident reports"}
        description={locale === "zh-CN" ? "查看崩溃、卡顿或进程退出时的记录。" : "Review crashes, stalls and process exits."}>
        <CrashReports locale={locale} />
      </SettingsRow>
    </SettingsGroup>
    <ApplicationConfigurationDetails locale={locale} />
    <SettingsGroup title={t.storageMaintenance}><footer><ActionButton purpose="assist" onClick={() => setMaintenanceOpen(true)}>{t.details}</ActionButton></footer></SettingsGroup>
    {maintenanceOpen && <StorageMaintenance t={t} locale={locale} onClose={() => setMaintenanceOpen(false)} />}
  </div>;
}
