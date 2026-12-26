import "@desktop/styles/app.scss";
import "@desktop/styles/appearance.scss";
import "./desktop";
import React from "react";
import { createRoot } from "react-dom/client";
import { Tooltip } from "@base-ui/react/tooltip";
import { AcceptInteractionProvider } from "@desktop/features/projects/AcceptInteraction";
import { workspaceStore } from "@desktop/state/workspace/workspaceStore";
import { ProjectDesk } from "@desktop/features/projects/ProjectDesk";
import { zhCN as t } from "@desktop/i18n/locales/zh-CN";
import type { BoardChange } from "@desktop/types/change";

const noop = () => {};
const project = {
  id: "p", name: "Range test", sourcePath: "/fixture", managementPath: "/fixture/.sdable",
  sdablePath: "/fixture/.sdable", gitStatus: "existing", available: true,
} as const;

function App() {
  const [detail, setDetail] = React.useState<BoardChange | null>(null);
  return <Tooltip.Provider>
    <AcceptInteractionProvider t={t} desktop={false} projectId={project.id} operations={{}}
      executionFor={() => null} begin={() => true} finish={noop} dispatch={async () => {}}>
      <ProjectDesk
        workspaceContent={detail && <div><h2>{detail.title}</h2><button onClick={() => setDetail(null)}>Close detail</button></div>}
        project={project} loadingChanges={false} selectedChangeId={null} changeStageLabel={stage => stage}
        onSelectChange={noop} pendingChangeOperations={{}} isDraftRunnable={() => true} onAdvanceDraft={noop}
        onWorkRoundPlayback={async () => {}} onPrepareAccept={noop} onOpenChange={setDetail} sessionDropChangeId={null}
        onCreateChange={noop} activeSessionSpace="changes" onOpenBehavior={noop}
        onOpenChangeList={view => workspaceStore.navigate(project.id, { space: "changes", view })} behaviorPanel={null} behaviorCount={null} behaviorHeaderActions={null}
        behaviorContent={null} chatRail={null} settingsOpen={false} onOpenSettings={noop} t={t}
      />
    </AcceptInteractionProvider>
  </Tooltip.Provider>;
}

createRoot(document.getElementById("root")!).render(<App />);
