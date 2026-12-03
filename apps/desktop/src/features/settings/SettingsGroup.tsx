import { useId, type ReactNode } from "react";
import "./SettingsGroup.scss";

export function SettingsGroup({ title, description, actions, headingAction, children, className = "" }: {
  title: string; description?: string; actions?: ReactNode; headingAction?: ReactNode; children: ReactNode; className?: string;
}) {
  const id = useId();
  return <section className={`settings-group ${className}`} aria-labelledby={id}>
    <header className="settings-group__heading"><h2 id={id} className="settings-section-title">{title}</h2>{headingAction}</header>
    <div className="settings-group__content">
      {(description || actions) && <SettingsRow label={title} description={description}>{actions}</SettingsRow>}
      {children}
    </div>
  </section>;
}

export function SettingsRow({ label, description, children }: { label: ReactNode; description?: string | undefined; children?: ReactNode }) {
  return <div className="settings-row">
    <div className="settings-row__copy"><span className="settings-field-label">{label}</span>{description && <span className="settings-supporting">{description}</span>}</div>
    {children && <div className="settings-row__controls">{children}</div>}
  </div>;
}
