import { useApplicationStore } from "../../state/application/useApplicationStore";
import type { ReactNode } from "react";
import type { Translation } from "../../i18n/locales";

export type SettingsSection = "general" | "appearance" | "agents" | "workspace" | "resources" | "preview" | "runtime" | "about";
const names = {
  general: "settingsGeneral", appearance: "settingsAppearance", agents: "agentConnections",
  workspace: "environmentTitle", resources: "settingsResources", preview: "settingsPreview", runtime: "settingsRuntime", about: "about",
} as const satisfies Record<SettingsSection, keyof Translation>;

export function SettingsDirectory({ t, section, previewEnabled, onSectionChange }: {
  t: Translation;
  section: SettingsSection | null;
  previewEnabled: boolean;
  onSectionChange: (section: SettingsSection) => void;
}) {
  const version = useApplicationStore(({ update: { status } }) =>
    status.check.phase === "available" ? status.check.version : status.phase === "ready" ? status.version : null);
  return <div className="settings-frame__tabs">
    {(Object.keys(names) as SettingsSection[]).filter(item => previewEnabled || item !== "preview").map(item =>
      <button key={item} type="button" className="desk-entry" aria-current={section === item ? "page" : undefined}
        onClick={() => onSectionChange(item)}>
        <span>{t[names[item]]}{item === "about" && version ? " · " + version : ""}</span>
      </button>
    )}
  </div>;
}

export function SettingsWorkspace({ t, section, children }: { t: Translation; section: SettingsSection; children: ReactNode }) {
  return <section className="settings-surface" aria-labelledby="settings-title">
    <div className="settings-frame">
      <header className="settings-frame__header workspace-page-header" data-tauri-drag-region>
        <h1 id="settings-title" className="workspace-page-title">{t.settingsTitle}</h1>
        <span data-tauri-drag-region>{t[names[section]]}</span>
      </header>
      <div className="settings-frame__body">
        <main className="settings-frame__viewport"><div className="settings-frame__pane">{children}</div></main>
      </div>
    </div>
  </section>;
}
