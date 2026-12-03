import type { ReactNode } from "react";

export type SettingsSection = "general" | "appearance" | "agents" | "workspace" | "preview" | "runtime" | "about";

type SettingsWorkspaceProps = {
  title: string;
  section: SettingsSection;
  previewEnabled: boolean;
  labels: Record<SettingsSection, string>;
  onSectionChange: (section: SettingsSection) => void;
  children: ReactNode;
};

export function SettingsWorkspace({ title, section, previewEnabled, labels, onSectionChange, children }: SettingsWorkspaceProps) {
  return <section className="settings-surface" aria-labelledby="settings-title">
    <div className="settings-frame">
      <header className="settings-frame__header workspace-page-header">
        <h1 id="settings-title" className="workspace-page-title">{title}</h1>
      </header>
      <div className="settings-frame__body">
        <nav className="settings-frame__tabs" aria-label={title}>
          <div className="settings-frame__section-links">
            {(["general", "appearance", "agents", "workspace", "preview", "runtime", "about"] as const).filter(item => previewEnabled || item !== "preview").map((item) => <button type="button" className={section === item ? "active" : ""} aria-current={section === item ? "page" : undefined} onClick={() => onSectionChange(item)} key={item}>{labels[item]}</button>)}
          </div>
        </nav>
        <main className="settings-frame__viewport"><div className="settings-frame__pane">{children}</div></main>
      </div>
    </div>
  </section>;
}
