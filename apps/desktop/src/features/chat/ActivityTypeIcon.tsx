import { ShieldIcon } from "../../components/ui/icons";

export type ActivityTypeIconKind =
  | "compact"
  | "shield"
  | "retry"
  | "read"
  | "command"
  | "change"
  | "search"
  | "view-image"
  | "generate-image"
  | "tool";

type ActivityTypeIconProps = {
  kind: ActivityTypeIconKind;
};

export function ActivityTypeIcon({ kind }: ActivityTypeIconProps) {
  const common = {
    className: "assistant-activity__type-icon",
    "data-activity-icon": kind,
    viewBox: "0 0 16 16",
    fill: "none",
    stroke: "currentColor",
    strokeWidth: 1.25,
    strokeLinecap: "round" as const,
    strokeLinejoin: "round" as const,
    "aria-hidden": true,
  };

  switch (kind) {
    case "shield":
      return <ShieldIcon size={13} className={common.className} data-activity-icon={kind} aria-hidden="true" />;
    case "compact":
      return <svg {...common}><path d="M2.5 2h11M2.5 14h11M8 3.5v3m-2-2 2 2 2-2M8 12.5v-3m-2 2 2-2 2 2" /></svg>;
    case "retry":
      return <svg {...common}><path d="M13.25 8a5.25 5.25 0 1 1-1.6-3.79M13.5 2.5v3.25h-3.25" /></svg>;
    case "read":
      return <svg {...common}><path d="M2.25 3.5h3.1A2.65 2.65 0 0 1 8 6.15v6.1a2.65 2.65 0 0 0-2.65-2.65h-3.1zM13.75 3.5h-3.1A2.65 2.65 0 0 0 8 6.15v6.1a2.65 2.65 0 0 1 2.65-2.65h3.1z" /></svg>;
    case "command":
      return <svg {...common}><rect x="1.75" y="2.75" width="12.5" height="10.5" rx="1.5" /><path d="m4.25 6 2 2-2 2M8 10h3.25" /></svg>;
    case "change":
      return <svg {...common}><path d="M9.75 2.75H4A1.75 1.75 0 0 0 2.25 4.5V12A1.75 1.75 0 0 0 4 13.75h7.5A1.75 1.75 0 0 0 13.25 12V7.25" /><path d="m8.25 9.25.35-1.7 3.9-3.9a.9.9 0 0 1 1.27 1.27l-3.9 3.9z" /></svg>;
    case "search":
      return <svg {...common}><circle cx="7" cy="7" r="4.25" /><path d="m10.25 10.25 3.25 3.25" /></svg>;
    case "view-image":
      return <svg {...common}><rect x="2" y="2.5" width="12" height="11" rx="1.5" /><circle cx="5.25" cy="5.75" r="1" /><path d="m3.25 12 3.1-3.1 2.15 2.15 1.55-1.55 2.7 2.5" /></svg>;
    case "generate-image":
      return <svg {...common}><rect x="1.75" y="3.5" width="9.5" height="9" rx="1.5" /><path d="m3 11 2.3-2.3L7 10.4l1.15-1.15 1.85 1.8M12.75 1.75v3M11.25 3.25h3" /></svg>;
    case "tool":
      return <svg {...common}><path d="M9.65 3.1a3.25 3.25 0 0 0-4.1 4.1l-3.3 3.3a1.6 1.6 0 1 0 2.25 2.25l3.3-3.3a3.25 3.25 0 0 0 4.1-4.1l-1.95 1.1-1.5-1.5z" /></svg>;
  }
}
