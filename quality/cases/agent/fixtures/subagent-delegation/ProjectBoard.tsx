import type { ComponentProps } from "react";
import type { ProjectBoard as RealBoard } from "@desktop/features/projects/ProjectBoard";
export const ProjectBoard = ({
  workspaceContent,
}: ComponentProps<typeof RealBoard>) => <main>{workspaceContent}</main>;
