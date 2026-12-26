import type { ComponentProps } from "react";
import type { ProjectDesk as RealDesk } from "@desktop/features/projects/ProjectDesk";
export const ProjectDesk = ({
  workspaceContent,
}: ComponentProps<typeof RealDesk>) => <main>{workspaceContent}</main>;
