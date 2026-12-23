import { useState } from "react";
import type { Change } from "../../types/change";
import type { ChangeRuntimeView } from "../../types/projection";
import type { AttemptServiceBinding } from "../../types/runtime";
import type { Translation, Locale } from "../../i18n/locales";
import { copyText } from "../../lib/clipboard";
import { IconButton } from "../../components/ui/IconButton";
import { CopyIcon, FolderIcon } from "../../components/ui/icons";
import { AttemptPreparationReceipt } from "./AttemptPreparationReceipt";
import { WorkspaceUsage } from "./WorkspaceUsage";
import { AttemptResources } from "./AttemptResources";
import { ExecutionLogs } from "./ExecutionLogs";
import { AgentInteraction } from "../chat/AgentInteraction";
import { BoundActionReadbacks } from "../actions/BoundActionReadbacks";
import { ChangeHumanDecisions } from "./ChangeHumanDecisions";
import { ChangeDetailStatus } from "./ChangeDetailStatus";

export function ChangeRuntimePanel(props: { active?: boolean; blockerTarget?: { blockerId: string } | null; change: Change; runtime?: ChangeRuntimeView | null; services: AttemptServiceBinding[]; workspacePath: string | null; revealingWorkspace: boolean; onOpenWorkspace: () => void; t: Translation; locale: Locale }) {
  return <ChangeRuntimePanelContent key={JSON.stringify([props.change.projectId, props.change.id])} {...props} />;
}

function ChangeRuntimePanelContent(props: Parameters<typeof ChangeRuntimePanel>[0]) {
  const zh = props.locale === "zh-CN";
  const [round, setRound] = useState({ visible: false, highlight: false });
  const [interaction, setInteraction] = useState({ visible: false, highlight: false });
  const visible = Boolean(interaction.visible || round.visible);
  const { projectId, id: changeId } = props.change;
  const workspaceBranch = props.change.workspace?.baseRef ?? props.change.observation?.refName ?? null;
  const targetBranch = props.change.destinationRef ?? props.change.frozenDefinition?.destinationRef ?? props.runtime?.attempt?.targetRef ?? null;
  return <div className="change-runtime-panel">
    <ChangeDetailStatus change={props.change} runtime={props.runtime ?? null} locale={props.locale} />
    {!props.change.attemptId && <p className="change-runtime-empty">{zh ? "尚未开始运行，资源图表暂无采样。" : "No run yet. Resource charts have no samples."}</p>}
    <BoundActionReadbacks changeId={props.change.id} locale={props.locale} />
    <section className="change-runtime-attention" hidden={!visible} aria-label={zh ? "等待 Human 决策" : "Human decisions"}
      data-enter-highlight={interaction.highlight || round.highlight || undefined}>
      <h3 className="change-card-detail__title">{zh ? "等待 Human 决策" : "Human decisions"}</h3>
      <AgentInteraction projectId={projectId} changeId={changeId} locale={props.locale} runtimeErrors
        onBlockerPresentation={setInteraction} filter={item => item.payload.kind !== "definitionRevision"} />
      {props.active !== false && <ChangeHumanDecisions projectId={projectId} changeId={changeId}
        locale={props.locale} target={props.blockerTarget ?? null} onPresentation={setRound} />}
    </section>
    <section className="change-runtime-group execution-workspace__environment" aria-label={props.t.environmentTitle}>
      <h3 className="change-card-detail__title">{zh ? "工作区" : "Workspace"}</h3>
      {props.workspacePath && <div className="change-runtime-workspace">
        <div className="change-runtime-workspace__path">
          <FolderIcon size={14} aria-hidden="true" />
          <code title={props.workspacePath}>{props.workspacePath}</code>
        </div>
        <span className="change-runtime-workspace__actions">
          <IconButton purpose="assist" label={props.t.openWorktree} onClick={props.onOpenWorkspace} disabled={props.revealingWorkspace}><FolderIcon size={14} /></IconButton>
          <IconButton purpose="assist" label={zh ? "复制路径" : "Copy path"} onClick={() => void copyText(props.workspacePath!, { locale: props.locale, title: zh ? "复制路径" : "Copy path" }).catch(() => undefined)}><CopyIcon size={14} /></IconButton>
          {props.change.attemptId && <WorkspaceUsage projectId={props.change.projectId} attemptId={props.change.attemptId} workspacePath={props.workspacePath} locale={props.locale} />}
        </span>
      </div>}
      {(workspaceBranch || targetBranch) && <dl className="change-runtime-workspace__branches">
        {workspaceBranch && <div><dt>{zh ? "所属分支" : "Workspace branch"}</dt><dd><code>{workspaceBranch}</code></dd></div>}
        {targetBranch && <div><dt>{zh ? "目标分支" : "Target branch"}</dt><dd><code>{targetBranch}</code></dd></div>}
      </dl>}
      {props.active !== false && props.change.attemptId && <AttemptPreparationReceipt
        key={`preparation:${props.change.attemptId}`} projectId={projectId} attemptId={props.change.attemptId}
        revision={props.change.revision} t={props.t} />}
      <AttemptResources key={props.change.attemptId ?? "idle"} projectId={props.change.projectId} attemptId={props.change.attemptId} services={props.services} t={props.t} />
    </section>
    {props.change.attemptId && <section className="change-runtime-group"><h3 className="change-card-detail__title">{zh ? "日志" : "Logs"}</h3><ExecutionLogs services={props.services} locale={props.locale} /></section>}
  </div>;
}
