import { useEffect, useState, type ReactNode } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { toAppResponseError } from "../../lib/errors";
import { locales, type Locale } from "../../i18n/locales";
import { DefinitionReview } from "./DefinitionReview";
import { DefinitionPlanDialog } from "./DefinitionPlanDialog";
import { DefinitionPlanPill } from "./DefinitionPlanAnchor";
import type {
  InitiativePlanMemberMaterial, InitiativePlanProposalMaterial, InitiativePlanVersionMaterial,
  InitiativeRecord,
} from "../../types/session";

export type OpenedInitiative =
  | { kind: "proposal"; initiativeId: string; versionId?: string | null }
  | { kind: "initiative"; initiativeId: string };

export type InitiativeEntry =
  | { kind: "proposal"; initiativeId: string; title: string; versionId?: string | null; submitted: boolean }
  | { kind: "initiative"; initiativeId: string; title: string };

export type InitiativeConfirm = (input: {
  initiativeId: string; versionId: string; fingerprint: string; commandId: string;
}) => Promise<unknown>;

function memberKey(member: InitiativePlanMemberMaterial) {
  return member.member.kind === "plan" ? member.member.planId : member.member.changeId;
}

function memberTitle(member: InitiativePlanMemberMaterial) {
  return member.title
    ?? (member.member.kind === "plan" ? member.member.planId : member.member.changeId);
}

function dependencyNote(member: InitiativePlanMemberMaterial, locale: Locale) {
  if (!member.dependsOn.length) return null;
  return <small>{locale === "zh-CN" ? "直接前序：" : "Depends on: "}{member.dependsOn.join("、")}</small>;
}

function MemberDetails({ member, locale, identity }: {
  member: InitiativePlanMemberMaterial; locale: Locale; identity: string;
}) {
  return <details className="initiative-plan-member" data-initiative-member={memberKey(member)}>
    <summary>
      <span>{memberTitle(member)}</span>
      {member.changeStage && <small> · {member.changeStage}</small>}
    </summary>
    {dependencyNote(member, locale)}
    {member.description && <p>{member.description}</p>}
    {member.review && <DefinitionReview review={member.review} locale={locale} hideTitle hideStatus
      viewIdentity={`${identity}:${memberKey(member)}`} />}
  </details>;
}

function ChangeMemberDetails({ member, locale }: {
  member: InitiativeRecord["members"][number]; locale: Locale;
}) {
  return <details className="initiative-plan-member" data-initiative-member={member.changeId}>
    <summary>
      <span>{member.title ?? member.changeId}</span>
      {member.stage && <small> · {member.stage}</small>}
    </summary>
    {member.dependsOn.length > 0 && <small>{locale === "zh-CN" ? "直接前序：" : "Depends on: "}{member.dependsOn.join("、")}</small>}
    {member.description && <p>{member.description}</p>}
  </details>;
}

function VersionBody({ proposal, version, locale, identity, onConfirm, confirmState }: {
  proposal: InitiativePlanProposalMaterial;
  version: InitiativePlanVersionMaterial;
  locale: Locale;
  identity: string;
  onConfirm?: InitiativeConfirm | undefined;
  confirmState?: { busy: boolean; error: unknown } | undefined;
}) {
  const zh = locale === "zh-CN";
  const check = version.check;
  const checkState = !check ? (zh ? "尚未检查" : "Not checked")
    : check.status === "passed" ? (zh ? "整图检查通过" : "Whole-graph check passed")
    : (zh ? "整图检查冲突" : "Whole-graph check conflict");
  return <section className="initiative-plan-version" data-initiative-version={version.versionId}>
    <header>
      <h3>{version.title}</h3>
      <small>{zh ? `版本 ${version.sequence}` : `Version ${version.sequence}`}</small>
    </header>
    <p>{version.description}</p>
    {version.confirmed && <p role="status">{zh ? "此版本已确认。" : "This version is confirmed."}</p>}
    <dl className="initiative-plan-facts">
      <div><dt>{zh ? "目标分支" : "Destination"}</dt><dd><code>{proposal.destinationRef}</code></dd></div>
      <div><dt>{zh ? "固定基线" : "Fixed base"}</dt><dd><code>{proposal.baseCommit}</code></dd></div>
      <div><dt>{zh ? "检查" : "Check"}</dt><dd>{checkState}</dd></div>
    </dl>
    {check && check.status !== "passed" && <ul className="initiative-plan-conflicts">
      {check.diagnostics?.map((diagnostic, index) =>
        <li key={index}><ErrorProjection error={toAppResponseError(diagnostic, locales[locale].unknownError)} locale={locale} /></li>)}
    </ul>}
    <h4>{zh ? "成员与依赖" : "Members and dependencies"}</h4>
    {version.members.length === 0
      ? <p role="status">{zh ? "此版本尚无成员。" : "This version has no members yet."}</p>
      : version.members.map(member => <MemberDetails key={memberKey(member)} member={member}
          locale={locale} identity={`${identity}:${version.versionId}`} />)}
    {version.canConfirm && onConfirm && <div className="initiative-plan-confirm">
      <ActionButton purpose="assist" disabled={confirmState?.busy}
        onClick={() => void onConfirm({
          initiativeId: proposal.initiativeId,
          versionId: version.versionId,
          fingerprint: version.fingerprint,
          commandId: `${proposal.initiativeId}:${version.versionId}`,
        })}>
        {zh ? "确认整组并创建专项" : "Confirm the whole group"}
      </ActionButton>
      {confirmState?.error != null && <ErrorProjection error={toAppResponseError(confirmState.error, locales[locale].unknownError)} locale={locale} />}
    </div>}
  </section>;
}

function ProposalDialog({ proposal, opened, locale, onClose, onConfirm, confirmState }: {
  proposal: InitiativePlanProposalMaterial;
  opened: Extract<OpenedInitiative, { kind: "proposal" }>;
  locale: Locale;
  onClose: () => void;
  onConfirm?: InitiativeConfirm | undefined;
  confirmState?: { busy: boolean; error: unknown } | undefined;
}) {
  const zh = locale === "zh-CN";
  const versions = proposal.versions;
  const preferred = opened.versionId
    ? versions.find(version => version.versionId === opened.versionId)
    : versions.at(-1);
  const [selected, setSelected] = useState(preferred?.versionId ?? null);
  useEffect(() => { setSelected(preferred?.versionId ?? null); }, [preferred?.versionId]);
  const version = versions.find(item => item.versionId === selected) ?? preferred;
  const tabs = versions.map((item, index) => ({
    id: item.versionId,
    label: zh ? `版本 ${index + 1}` : `Version ${index + 1}`,
    disabled: false,
  }));
  return <DefinitionPlanDialog locale={locale} onClose={onClose}
    title={version?.title ?? proposal.initiativeId}
    plans={tabs.length > 1 ? { id: selected, detail: proposal.initiativeId, tabs, select: setSelected } : undefined}>
    {proposal.confirmed && <p role="status">{zh ? "此专项方案已确认。" : "This initiative proposal is confirmed."}</p>}
    {version
      ? <VersionBody proposal={proposal} version={version} locale={locale}
          identity={proposal.initiativeId} onConfirm={onConfirm} confirmState={confirmState} />
      : <p role="status">{opened.versionId
        ? (zh ? "此专项方案版本不可读。" : "This initiative proposal version is unavailable.")
        : (zh ? "此专项方案暂无版本。" : "This initiative proposal has no version.")}</p>}
  </DefinitionPlanDialog>;
}

function InitiativeDialog({ initiative, locale, onClose }: {
  initiative: InitiativeRecord; locale: Locale; onClose: () => void;
}) {
  const zh = locale === "zh-CN";
  return <DefinitionPlanDialog locale={locale} onClose={onClose} title={initiative.title}>
    <section className="initiative-plan-version" data-initiative-id={initiative.initiativeId}>
      <p>{initiative.description}</p>
      <dl className="initiative-plan-facts">
        <div><dt>{zh ? "来源方案" : "Source proposal"}</dt><dd><code>{initiative.source.initiativePlanId}</code></dd></div>
        <div><dt>{zh ? "确认版本" : "Confirmed version"}</dt><dd><code>{initiative.source.versionId}</code></dd></div>
      </dl>
      <h4>{zh ? "成员与依赖" : "Members and dependencies"}</h4>
      {initiative.members.length === 0
        ? <p role="status">{zh ? "此专项暂无成员。" : "This initiative has no members."}</p>
        : initiative.members.map(member => <ChangeMemberDetails key={member.changeId} member={member} locale={locale} />)}
      {initiative.mappings.length > 0 && <>
        <h4>{zh ? "成员映射" : "Member mappings"}</h4>
        <ul>{initiative.mappings.map(mapping =>
          <li key={mapping.planId}><code>{mapping.planId}</code> → <code>{mapping.changeId}</code></li>)}</ul>
      </>}
    </section>
  </DefinitionPlanDialog>;
}

export function InitiativePlanDialogs({ opened, proposals, initiatives, locale, onClose, onConfirm, confirmState }: {
  opened: OpenedInitiative | null;
  proposals: InitiativePlanProposalMaterial[];
  initiatives: InitiativeRecord[];
  locale: Locale;
  onClose: () => void;
  onConfirm?: InitiativeConfirm | undefined;
  confirmState?: { busy: boolean; error: unknown } | undefined;
}) {
  if (!opened) return null;
  if (opened.kind === "initiative") {
    const initiative = initiatives.find(item => item.initiativeId === opened.initiativeId);
    return initiative ? <InitiativeDialog initiative={initiative} locale={locale} onClose={onClose} />
      : <DefinitionPlanDialog locale={locale} title={opened.initiativeId} onClose={onClose}>
        <p role="status">{locale === "zh-CN" ? "此专项在当前会话中不可读。" : "This initiative is unavailable in this conversation."}</p>
      </DefinitionPlanDialog>;
  }
  const proposal = proposals.find(item => item.initiativeId === opened.initiativeId);
  return proposal
    ? <ProposalDialog proposal={proposal} opened={opened} locale={locale}
        onClose={onClose} onConfirm={onConfirm} confirmState={confirmState} />
    : <DefinitionPlanDialog locale={locale} title={opened.initiativeId} onClose={onClose}>
      <p role="status">{locale === "zh-CN" ? "此专项方案在当前会话中不可读。" : "This initiative proposal is unavailable in this conversation."}</p>
    </DefinitionPlanDialog>;
}

export function InitiativePlanEntries({ entries, locale, onOpen }: {
  entries: InitiativeEntry[];
  locale: Locale;
  onOpen: (opened: OpenedInitiative) => void;
}): ReactNode {
  const zh = locale === "zh-CN";
  return <>
    {entries.map(entry => entry.kind === "proposal"
      ? <DefinitionPlanPill key={`proposal:${entry.initiativeId}:${entry.versionId ?? ""}`} locale={locale}
        label={zh ? "专项方案" : "Initiative"} reference={entry.initiativeId}
        title={entry.title}
        status={entry.submitted
          ? (zh ? "专项方案已送审" : "Initiative submitted")
          : (zh ? "专项方案草稿" : "Initiative draft")}
        onOpen={() => onOpen({ kind: "proposal", initiativeId: entry.initiativeId, versionId: entry.versionId ?? null })} />
      : <DefinitionPlanPill key={`initiative:${entry.initiativeId}`} locale={locale}
        label={zh ? "专项" : "Initiative"} reference={entry.initiativeId}
        title={entry.title}
        status={zh ? "执行专项" : "Active initiative"}
        onOpen={() => onOpen({ kind: "initiative", initiativeId: entry.initiativeId })} />)}
  </>;
}
