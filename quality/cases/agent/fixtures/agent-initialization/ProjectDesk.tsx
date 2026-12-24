import type {ComponentProps} from "react";
import type {ProjectDesk as Actual} from "@desktop/features/projects/ProjectDesk";
export const ProjectDesk=({workspaceContent,chatRail,behaviorHeaderActions,settingsOpen,settingsContent}:ComponentProps<typeof Actual>)=><main>{behaviorHeaderActions}{chatRail}{settingsOpen ? settingsContent : workspaceContent}</main>;
