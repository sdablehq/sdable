import { useRef, type ReactNode } from "react";
import { Popover } from "@base-ui/react/popover";
import { usePopupContainer } from "../../components/ui/PopupContainer";
import { ArrowLeftIcon, ChevronDownIcon, ProjectBoxIcon } from "../../components/ui/icons";
import type { Translation } from "../../i18n/locales";
import type { Project } from "../../types/project";
import "./project-access.scss";

type Props = {
  project: Project;
  compact: boolean;
  children?: ReactNode;
  open: boolean;
  onOpenChange: (open: boolean) => void;
  onReturn: () => void;
  t: Translation;
};

export function ProjectAccessLabel({ name }: { name: string }) {
  return <><span>{name}</span><ChevronDownIcon size={14} aria-hidden="true" /></>;
}

export function ProjectAccessMenu({ children, project, compact, open, onOpenChange, onReturn, t }: Props) {
  const popup = usePopupContainer();
  const popupRef = useRef<HTMLDivElement>(null);
  return <Popover.Root modal={false} open={open} onOpenChange={onOpenChange}>
    <Popover.Trigger
      className="workspace-project project-access-trigger project-access-trigger--nav"
      data-project-access="nav"
      data-project-access-active="true"
      aria-label={project.name}
      aria-haspopup="dialog"
      title={project.name}
    >
      {compact ? <ProjectBoxIcon aria-hidden="true" /> : <ProjectAccessLabel name={project.name} />}
    </Popover.Trigger>
    <Popover.Portal {...popup}>
      <Popover.Positioner
        className="project-access-positioner"
        side={compact ? "right" : "bottom"}
        sideOffset={6}
        align="end"
        collisionPadding={8}
      >
        <Popover.Popup ref={popupRef} className="project-access-menu" aria-label={t.projectInfo} initialFocus={popupRef}>
          <div className="project-access-menu__heading">
            <ProjectBoxIcon size={17} aria-hidden="true" />
            <strong translate="no" dir="auto">{project.name}</strong>
          </div>
          <Popover.Description className="project-access-menu__path" translate="no" dir="ltr">{project.sourcePath}</Popover.Description>
          {children}
          <button type="button" className="project-access-menu__return" onClick={() => { onOpenChange(false); onReturn(); }}>
            <ArrowLeftIcon size={15} aria-hidden="true" />
            <span>{t.backToProjects}</span>
          </button>
        </Popover.Popup>
      </Popover.Positioner>
    </Popover.Portal>
  </Popover.Root>;
}
