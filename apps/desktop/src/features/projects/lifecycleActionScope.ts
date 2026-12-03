import type { Dispatch, RefObject, SetStateAction } from "react";
import type { Locale, Translation } from "../../i18n/locales";
import type { AcceptProgress, Attempt, Change } from "../../types/change";
import type { ChangeSummaryProjection } from "../../types/projection";
import type { Project, ProjectWorkspaceView } from "../../types/project";
import type { SessionSpace } from "../../types/session";
import type { AttemptServiceBinding } from "../../types/runtime";
import type { ApplicationCommandError } from "../../lib/errors";
import type { ProjectStore } from "../../state/project/projectStore";
import type { ChatSurfaceState } from "../../state/workspace/workspaceStore";
import type { ProjectPageDestination } from "./projectPageRoute";

type Setter<T> = Dispatch<SetStateAction<T>>;

export type LifecycleActionScope = {
  projectScope: ProjectStore;
  selectedProject: Project | null;
  selectedChange: Change | null;
  selectedAttempt: Attempt | null;
  selectedAttemptService: AttemptServiceBinding | null;
  changeRuntimeById: Record<string, Omit<ChangeSummaryProjection, "change">>;
  acceptProgress: AcceptProgress | null;
  locale: Locale;
  t: Translation;
  activeSessionSpace: SessionSpace;
  selectedProjectIdRef: RefObject<string | null>;
  selectedChatSessionIdRef: RefObject<string | null>;
  setSelectedChangeId: Setter<string | null>;
  setSessionActivationError: (value: string | ApplicationCommandError | null) => void;
  setChatSurface: Setter<ChatSurfaceState>;
  setWorkspaceView: Setter<ProjectWorkspaceView>;
  setError: (value: string | ApplicationCommandError | null) => void;
  navigatePage: (destination: ProjectPageDestination) => void;
};
