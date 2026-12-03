import type {ComponentProps} from "react";
import type {ProjectBoard as Actual} from "@desktop/features/projects/ProjectBoard";
export const ProjectBoard=({workspaceContent,chatRail,behaviorHeaderActions,settingsOpen,settingsContent}:ComponentProps<typeof Actual>)=><main>{behaviorHeaderActions}{chatRail}{settingsOpen ? settingsContent : workspaceContent}</main>;
