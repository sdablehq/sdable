import { useState } from "react";
import { ChangeWorkspaceSurface } from "../../../../apps/desktop/src/features/projects/ChangeWorkspaceSurface";
import { ChangeDetailWorkspace } from "../../../../apps/desktop/src/features/projects/ChangeDetailWorkspace";
import { ChangeStageTrack } from "../../../../apps/desktop/src/features/projects/ChangeStageTrack";
import { ChangeWorkspaceTabs } from "../../../../apps/desktop/src/features/projects/WorkspaceNavigation";
import { ChangeVerification } from "../../../../apps/desktop/src/features/projects/ChangeVerification";
import { ChangeRuntimePanel } from "../../../../apps/desktop/src/features/projects/ChangeRuntimePanel";
import { ExecutionDecisions } from "../../../../apps/desktop/src/features/projects/ExecutionDecisions";
import { DefinitionRevisionPanel } from "../../../../apps/desktop/src/features/projects/DefinitionRevisionPanel";
import type { ComponentProps } from "react";

type Props = ComponentProps<typeof ChangeVerification> & ComponentProps<typeof ChangeRuntimePanel> & Omit<ComponentProps<typeof ExecutionDecisions>, "active">;
export function ChangeWorkspaceFixture(props: Props) {
 const [view, setView] = useState<"detail" | "chat">("detail");
 const [selection, setSelection] = useState({activeTab: "requirements" as "definition" | "requirements" | "runtime" | "history", scrollTop: 0});
 const tabs = <ChangeWorkspaceTabs active={view} change={props.change} canOpenChat t={props.t} onOpenChat={()=>setView("chat")} onOpenDetail={()=>setView("detail")} />;
 return <ChangeWorkspaceSurface view={view}
 header={<header className="detail-workspace__header workspace-page-header"><h2>Board 窗口访问</h2>{tabs}</header>}
 stages={<ChangeStageTrack stage={props.change.stage} stageLabel={s=>s} stageTime={()=>null}/>}
 detail={<ChangeDetailWorkspace changeId="c" stage={props.change.stage} labels={{stageBook:"阶段",sections:"详情内容"}} viewState={selection} onViewStateChange={setSelection}
 tabLabels={{definition:"定义",requirements:"需求与验收",runtime:"运行",history:"记录"}}
 sections={[
 {id:"definition",label:"定义",content:<><p>变更描述</p><DefinitionRevisionPanel change={props.change} t={props.t} mode="confirm" /></>},
 {id:"requirements",label:"需求与验收",content:<ChangeVerification {...props}/>},
 {id:"runtime",label:"运行",content:<ChangeRuntimePanel {...props} active={view === "detail" && selection.activeTab === "runtime"}/>},
 {id:"history",label:"记录",content:<ExecutionDecisions change={props.change} locale={props.locale} active={view === "detail" && selection.activeTab === "history"}/>}]} />}
 discussion={<textarea aria-label="讨论草稿" defaultValue=""/>}
 preview={null}/>
}
