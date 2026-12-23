import { useLayoutEffect, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { DocumentTabs } from "../../components/ui/DocumentTabs";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { CommitIdentity } from "../../components/ui/CommitIdentity";
import { toAppResponseError } from "../../lib/errors";
import { locales, type Locale } from "../../i18n/locales";
import { DefinitionReview } from "./DefinitionReview";
import { DefinitionPlanDialog } from "./DefinitionPlanDialog";
import { InitiativeCreationProgress, type InitiativeProgressRead } from "./InitiativeCreationProgress";
import type {
  InitiativePlanMemberMaterial, InitiativePlanProposalMaterial, InitiativePlanReading,
  InitiativePlanSessionMaterials, InitiativePlanVersionMaterial, InitiativeReviewEntry,
} from "../../types/session";
import "./initiativePlanView.scss";

export type InitiativeConfirm = (input: {
  initiativeId: string; versionId: string; fingerprint: string; commandId: string;
}) => Promise<unknown>;

function memberKey({ member }: InitiativePlanMemberMaterial) {
  return member.kind === "plan" ? member.planId : member.changeId;
}

function MemberReader({ projectId, member, members, readings, locale, identity }: {
  projectId?: string | undefined;
  member: InitiativePlanMemberMaterial;
  members: InitiativePlanMemberMaterial[];
  readings?: Record<string, InitiativePlanReading> | undefined;
  locale: Locale;
  identity: string;
}) {
  const zh = locale === "zh-CN";
  const id = memberKey(member);
  const plan = member.member.kind === "plan" ? member.member : null;
  const reading = plan ? readings?.[plan.versionId] : undefined;
  const predecessors = member.dependsOn.map(key => members.find(item => memberKey(item) === key)?.title ?? key);
  return <>
    <header className="initiative-review__member-heading">
      <h3>{member.title ?? id}</h3>
      {member.changeStage && <small>{member.changeStage}</small>}
      {predecessors.length > 0 && <small>{zh ? "直接前序：" : "Depends on: "}{predecessors.join(zh ? "、" : ", ")}</small>}
    </header>
    {reading ? <DefinitionReview {...reading} projectId={projectId} locale={locale} hideTitle hideStatus
      viewIdentity={JSON.stringify([identity, id])} />
      : plan ? <p role="status">{zh ? "此方案正文不可读。" : "This proposal is unavailable."}</p>
      : member.description && <p>{member.description}</p>}
  </>;
}

function InitiativeMembers({ projectId, version, member, select, readings, locale, identity }: {
  projectId?: string | undefined;
  version: InitiativePlanVersionMaterial;
  member: InitiativePlanMemberMaterial | undefined;
  select: (id: string) => void;
  readings?: Record<string, InitiativePlanReading> | undefined;
  locale: Locale;
  identity: string;
}) {
  const region = useRef<HTMLDivElement>(null);
  const [vertical, setVertical] = useState(false);
  const members = version.members;
  useLayoutEffect(() => {
    const node = region.current;
    if (!node) return;
    const resize = new ResizeObserver(([entry]) => {
      if (entry) setVertical(entry.contentRect.width >= 640);
    });
    resize.observe(node);
    return () => resize.disconnect();
  }, []);
  const zh = locale === "zh-CN";
  return <div className="initiative-review__members" ref={region} data-orientation={vertical ? "vertical" : "horizontal"}>
    {member ? <DocumentTabs label={zh ? "专项成员方案" : "Initiative member proposals"}
      orientation={vertical ? "vertical" : "horizontal"}
      tabs={members.map((item, index) => ({ id: memberKey(item), label: `${zh ? "方案" : "Proposal "}${index + 1}` }))}
      value={memberKey(member)} onChange={select} className="initiative-review__member-panel">
      <MemberReader projectId={projectId} member={member} members={members} readings={readings} locale={locale} identity={identity} />
    </DocumentTabs> : <p role="status">{zh ? "尚无成员方案" : "No member proposals yet"}</p>}
  </div>;
}

type Selection = { initiativeId: string | null; memberId?: string | undefined };
type ConfirmOperation = { busy: boolean; error: unknown };
type CreationState = {
  initiativeId: string; versionId: string; fingerprint: string; commandId: string;
  error: unknown; open: boolean;
};

export function InitiativeReviewDialog({ projectId, entries, entry, materials, selection, onSelect, locale, identity, onClose,
  onConfirm, onReadProgress, confirmOperations, onOpenCanvas, refresh, reading, error }: {
  projectId?: string | undefined;
  entries: InitiativeReviewEntry[];
  entry?: InitiativeReviewEntry | undefined;
  materials?: InitiativePlanSessionMaterials | undefined;
  selection: Selection;
  onSelect: (id: string) => void;
  locale: Locale;
  identity: string;
  onClose: () => void;
  onConfirm?: InitiativeConfirm | undefined;
  onReadProgress?: InitiativeProgressRead | undefined;
  confirmOperations: Record<string, ConfirmOperation>;
  onOpenCanvas: (id: string) => void;
  refresh?: (() => void | Promise<unknown>) | undefined;
  reading?: boolean | undefined;
  error?: unknown;
}) {
  const zh = locale === "zh-CN";
  const proposal = entry && materials?.proposals.find(item => item.initiativeId === entry.initiativePlanId
    && item.versions.some(version => version.versionId === entry.versionId));
  const version = proposal?.versions.find(item => item.versionId === entry?.versionId);
  const accepted = materials?.initiatives.find(item => item.initiativeId === entry?.initiativeId);
  const [members, setMembers] = useState<Record<string, string | null>>({});
  const [creation, setCreation] = useState<CreationState | null>(null);
  const startedCommands = useRef(new Set<string>());
  const startCreation = (input: { initiativeId: string; versionId: string; fingerprint: string; commandId: string }, showProgress: boolean) => {
    if (!onConfirm) return;
    const operation = confirmOperations[input.versionId];
    if (!showProgress) {
      if (!operation?.busy) void onConfirm(input);
      return;
    }
    const first = !startedCommands.current.has(input.commandId) || operation?.error != null;
    startedCommands.current.add(input.commandId);
    setCreation(current => current?.commandId === input.commandId
      ? { ...current, open: true }
      : { ...input, error: null, open: true });
    if (!first || operation?.busy) return;
    void onConfirm(input).catch((error: unknown) => {
      startedCommands.current.delete(input.commandId);
      setCreation(current => current?.commandId === input.commandId ? { ...current, error } : current);
    });
  };
  const closeCreation = () => setCreation(current => current ? { ...current, open: false } : current);
  const saved = entry ? members[entry.initiativeId] : undefined;
  const anchor = entry && selection.initiativeId === entry.initiativeId ? selection.memberId : undefined;
  const requested = saved === undefined ? anchor : saved;
  const matched = version?.members.find(member => memberKey(member) === requested);
  const member = matched ?? version?.members[0];
  const memberId = member ? memberKey(member) : null;
  const memberMissing = !!(version && saved === undefined && anchor && !matched);
  if (entry && version && !memberMissing && saved !== memberId) {
    setMembers({ ...members, [entry.initiativeId]: memberId });
  }
  const label = zh ? "专项" : "Initiative";
  const canConfirm = version?.canConfirm && onConfirm;
  const shownCreation = creation && creation.initiativeId === entry?.initiativePlanId
    ? creation : null;
  return <DefinitionPlanDialog locale={locale} title={version?.title ?? entry?.title ?? label} onClose={onClose}
    destinationRef={version ? proposal?.destinationRef : undefined}
    reading={reading ?? false} pendingPlanId={reading || !version ? entry?.initiativeId : undefined}
    refresh={refresh ? { label: zh ? "刷新专项材料" : "Refresh initiative materials", onClick: refresh } : undefined}
    plans={entries.length > 0 ? {
      label: zh ? "会话专项" : "Session initiatives",
      id: entry?.initiativeId ?? null,
      tabs: entries.map((item, index) => ({ id: item.initiativeId, label: `${zh ? "专项" : "Initiative "}${index + 1}`, disabled: false })),
      select: onSelect,
    } : undefined}>
    {error != null && <ErrorProjection error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />}
    {version && proposal && entry ? <>
      {version.description && <p>{version.description}</p>}
      <dl className="initiative-plan-facts">
        <div><dt>{zh ? "固定基线" : "Fixed base"}</dt><dd><CommitIdentity commit={proposal.baseCommit} locale={locale} /></dd></div>
        <div><dt>{zh ? "检查" : "Check"}</dt><dd>{version.check?.status === "passed"
          ? (zh ? "整图检查通过" : "Graph check passed")
          : version.check?.status === "conflict" ? (zh ? "整图检查冲突" : "Graph check conflict")
            : (zh ? "尚未检查" : "Not checked")}</dd></div>
      </dl>
      {version.check?.status === "conflict" && version.check.diagnostics?.map((diagnostic, index) =>
        <ErrorProjection key={index} error={toAppResponseError(diagnostic, locales[locale].unknownError)} locale={locale} />)}
      {memberMissing && <p role="status">{zh ? "当前专项正文不包含此方案。" : "The current initiative does not contain this proposal."}</p>}
      <InitiativeMembers projectId={projectId} version={version} member={member}
        select={id => setMembers(previous => ({ ...previous, [entry.initiativeId]: id }))}
        readings={materials?.planReadings} locale={locale}
        identity={JSON.stringify([identity, entry.initiativeId])} />
    </> : <p role="status">{reading ? (zh ? "正在读取专项…" : "Reading initiatives…")
      : !entry && selection.initiativeId ? (zh ? "此专项已不可用。" : "This initiative is unavailable.")
        : (zh ? "专项正文不可读。" : "Initiative text unavailable.")}</p>}
    {entry && (accepted || canConfirm) && <section className="definition-review__actions"
        aria-label={zh ? "专项操作" : "Initiative actions"}>
        {accepted && <ActionButton purpose={canConfirm ? "assist" : "advance"} onClick={() => onOpenCanvas(entry.initiativeId)}>
          {zh ? "打开专项画布" : "Open initiative canvas"}
        </ActionButton>}
        {canConfirm && proposal && version && <ConfirmInitiative proposal={proposal} version={version}
          onStart={startCreation} progress={proposal.target.kind === "create"}
          closedError={shownCreation && !shownCreation.open ? shownCreation.error : null}
          operation={confirmOperations[version.versionId]} locale={locale} />}
      </section>}
    {shownCreation?.open && <InitiativeCreationProgress commandId={shownCreation.commandId}
      initiativeId={shownCreation.initiativeId} versionId={shownCreation.versionId}
      read={onReadProgress}
      operationError={shownCreation.error ?? (shownCreation.versionId !== version?.versionId
        ? undefined : confirmOperations[shownCreation.versionId]?.error)}
      locale={locale} onClose={closeCreation}
      onOpenCanvas={() => { setCreation(null); onOpenCanvas(shownCreation.initiativeId); }} />}
    {!version && refresh && <ActionButton purpose="assist" disabled={reading && error == null} onClick={() => void refresh()}>
      {locales[locale].retry}
    </ActionButton>}
  </DefinitionPlanDialog>;
}

function ConfirmInitiative({ proposal, version, onStart, progress, closedError, operation, locale }: {
  proposal: InitiativePlanProposalMaterial;
  version: InitiativePlanVersionMaterial;
  onStart: (input: { initiativeId: string; versionId: string; fingerprint: string; commandId: string }, showProgress: boolean) => void;
  progress: boolean;
  closedError?: unknown;
  operation?: ConfirmOperation | undefined;
  locale: Locale;
}) {
  const creating = proposal.target.kind === "create";
  const error = closedError ?? operation?.error;
  return <>
    {error != null && <ErrorProjection error={toAppResponseError(error, locales[locale].unknownError)} locale={locale} />}
    <ActionButton purpose="advance" aria-busy={(creating && operation?.busy) || undefined} onClick={() => onStart({
      initiativeId: proposal.initiativeId,
      versionId: version.versionId,
      fingerprint: version.fingerprint,
      commandId: `${proposal.initiativeId}:${version.versionId}`,
    }, progress)}>
      {version.confirmed ? locales[locale].retry : locale === "zh-CN" ? (creating ? "创建专项" : "更新专项") : (creating ? "Create initiative" : "Update initiative")}
    </ActionButton>
  </>;
}
