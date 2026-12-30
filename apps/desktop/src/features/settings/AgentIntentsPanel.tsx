import { useEffect, useRef, useState } from "react";
import { connectionLayersFor, catalogFailureOwner } from "../../components/agent/agentConnection";
import { selectableAgents } from "../../components/agent/agentCatalog";
import { AgentModelSelection, AgentSelection } from "../../components/agent/AgentModelSelection";
import { ObserveOptions } from "./ObserveOptions";
import { AgentPermissionSelection } from "../../components/agent/AgentPermissionSelection";
import { ActionButton } from "../../components/ui/ActionButton";
import { IconButton } from "../../components/ui/IconButton";
import { SourceExplanation } from "../../components/ui/SourceExplanation";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { DeleteIcon, AddIcon, WarningIcon } from "../../components/ui/icons";
import { agentIntentCopy } from "../../i18n/agentIntentCopy";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";
import type { Locale, Translation } from "../../i18n/locales";
import type { AgentMetadataCache } from "../../types/session";
import type { AgentIntent, IntentConfigurationInput, IntentSelectionStatus } from "../../types/agentIntent";
import type { useAgentIntents } from "./useAgentIntents";
import "../../styles/agent-intents.scss";

import { intents, allowsSubagents, blank, input, saveInput, fromProjection, editSelection, executableIntent, configurationSignature, type Row } from "./agentIntentDraft";
const subagentPreferences = ["cost", "balanced", "capability"] as const;

type Props = { historical?: boolean; onRepair?: (adapter: string, returnTo: HTMLElement) => void; state: ReturnType<typeof useAgentIntents>; metadata: AgentMetadataCache; locale: Locale; t: Translation; projectId?: string | undefined; onRetryModels: (agent: string) => void; onEnsureModels?: (agent: string) => Promise<void> | void; onLoadModelParameters?: (agent: string, model: string) => void };

type IntentSelectionLike = { agent: string; model: string; reasoningEffort: string | null; serviceTier: string | null };

function intentSelectionSummary(selection: IntentSelectionLike | null | undefined, metadata: AgentMetadataCache, copy: typeof agentIntentCopy[Locale], t: Translation) {
  if (!selection || !selection.agent) return null;
  const agent = metadata.definitions.find(definition => definition.adapter === selection.agent)?.name ?? selection.agent;
  const model = metadata.entries[selection.agent]?.models.find(option => option.id === selection.model)?.name ?? selection.model ?? t.agentModel;
  const supportsTiers = metadata.entries[selection.agent]?.models.find(option => option.id === selection.model)?.supportedServiceTiers.length ?? 0;
  const speed = selection.serviceTier === "fast" ? t.agentFastSpeed
    : selection.serviceTier === null && supportsTiers > 0 ? t.agentStandardSpeed : selection.serviceTier;
  const options = [selection.reasoningEffort, speed].filter(Boolean).join(" · ");
  return { agent, model, options, text: [agent, model, options].filter(Boolean).join(" · ") || copy.selectAgent };
}

function intentBranch(index: number, count: number) {
  const x = ((index + 0.5) * 800) / count;
  const direction = x < 400 ? -1 : x > 400 ? 1 : 0;
  if (direction === 0) return "M400 0 V46";
  return `M400 0 V12 Q400 18 ${400 + direction * 6} 18 H${x - direction * 6} Q${x} 18 ${x} 24 V46`;
}

export function AgentIntentsPanel({ historical, onRepair, state, metadata, locale, t, projectId, onRetryModels, onEnsureModels, onLoadModelParameters }: Props) {
  const copy = agentIntentCopy[locale];
  const [draft, setDraft] = useState<ReturnType<typeof fromProjection> | null>(null);
  const [revision, setRevision] = useState<string | null>(null);
  const [baseline, setBaseline] = useState<string | null>(null);
  const dirty = draft !== null && baseline !== configurationSignature(draft);
  useUnsavedDraft(projectId, "agent-intents-draft", dirty);
  const [selected, setSelected] = useState<AgentIntent>("discuss");
  const [focused, setFocused] = useState<AgentIntent>("discuss");
  const buttons = useRef<Partial<Record<AgentIntent, HTMLButtonElement | null>>>({});
  const { projection } = state;
  useEffect(() => {
    if (projection && !dirty && (!draft || projection.configuration.revision !== revision)) {
      const next = fromProjection(projection);
      setDraft(next);
      setBaseline(configurationSignature(next));
      setRevision(projection.configuration.revision);
    }
  }, [projection, dirty, revision, draft]);
  const change = (next: NonNullable<typeof draft>) => { setDraft(next); };
  const permissionModesFor = (row: Row) => (row.agent ? projection?.permissionModes[row.agent] : undefined) ?? [];
  const permissionValid = (row: Row) => {
    if (row.managedExecutionPermission === null) return false;
    const modes = permissionModesFor(row);
    return modes.length > 0 ? modes.includes(row.managedExecutionPermission) : row.saved;
  };
  const complete = (row: Row, executable: boolean) => {
    if (!row.agent || !row.model) return false;
    if (executable && !permissionValid(row)) return false;
    if (row.saved) return true;
    const model = metadata.entries[row.agent]?.models.find(model => model.id === row.model);
    return Boolean(model && (!model.supportedReasoningEfforts.length || row.reasoningEffort) && (!model.supportedServiceTiers.length || row.serviceTier !== ""));
  };
  const defaultStatus = (row: Row) => {
    if (!row.saved || !projection) return undefined;
    const key = JSON.stringify(input(row));
    const index = projection.configuration.defaultSelections.findIndex(value => JSON.stringify(input(value)) === key);
    return projection.defaultStatuses[index];
  };
  const customObserver = draft?.nodes.observe.selection;
  const observationChoices = customObserver ? [customObserver] : draft?.rows ?? [];
  const observationTarget = observationChoices.find(row => {
    if (!row.agent || !row.model || !permissionModesFor(row).includes("requestApproval")) return false;
    const status = customObserver ? projection?.intentStatuses.observe : defaultStatus(row);
    return !row.saved || status?.state !== "unavailable";
  });
  const observeUnavailable = draft?.observation.independent && !observationTarget;
  const valid = Boolean(draft?.rows.length && draft.rows.every(row => complete(row, true)) && intents.every(intent => !draft.nodes[intent].selection || complete(draft.nodes[intent].selection!, executableIntent(intent))));
  const conflict = Boolean(projection && dirty && revision !== projection.configuration.revision);
  const draftDefault = draft?.rows.find(row => row.agent && row.model) ?? null;
  const draftDefaultSummary = intentSelectionSummary(draftDefault, metadata, copy, t);
  const save = async () => {
    if (!draft || !valid || revision === null) return;
    const savedSelection = (intent: AgentIntent, row: Row) => {
      const value = saveInput(row);
      return executableIntent(intent) ? value : { ...value, managedExecutionPermission: null };
    };
    const configuration: IntentConfigurationInput = {
      defaultSelections: draft.rows.map(saveInput),
      intents: Object.fromEntries(intents.map(intent => {
        const node = draft.nodes[intent];
        return [intent, {
          selection: node.selection ? savedSelection(intent, node.selection) : null,
          prompt: node.prompt,
          preferSubagents: allowsSubagents(intent) && node.preferSubagents,
          reuseWorker: intent === "execute" && node.reuseWorker,
          ...(intent === "observe" ? { observation: draft.observation } : {}),
        }];
      })),
      subagentModelPreference: draft.subagentModelPreference,
    };
    const result = await state.save(revision, configuration);
    if (result) {
      setRevision(result.configuration.revision);
      const saved = fromProjection(result);
      setDraft({ ...saved, rows: saved.rows.map((row, index) => ({ ...row, key: draft.rows[index]?.key ?? row.key })) });
      setBaseline(configurationSignature(fromProjection(result)));
    }
  };
  const rowControl = (row: Row, update: (row: Row) => void, executable: boolean, status?: IntentSelectionStatus) => {
    const discovery = row.agent ? metadata.modelDiscovery?.[row.agent] : undefined;
    const onDemand = Boolean(row.agent && metadata.definitions.some(definition => definition.adapter === row.agent && definition.modelDiscovery === "onDemand"));
    const failureOwner = !onDemand && catalogFailureOwner(connectionLayersFor(metadata, row.agent), discovery, metadata.modelDiscoveryDiagnostics?.[row.agent]);
    const permissionModes = executable ? permissionModesFor(row) : [];
    return <div className="intent-selection">
    <AgentSelection agents={selectableAgents(metadata)} agent={row.agent} label={copy.selectAgent} allowEmpty disabled={state.saving} onChange={agent => update(editSelection({ ...blank(), key: row.key }, { agent }, metadata.entries[agent]?.runtimeFingerprint))} />
    {failureOwner ? <span>{row.model || t.agentModel}</span> : row.agent && <AgentModelSelection variant="composer" preserveEmpty models={metadata.entries[row.agent]?.models ?? []} discovery={discovery ? { ...discovery, diagnostic: metadata.modelDiscoveryDiagnostics?.[row.agent] ?? null } : undefined} model={row.model} reasoningEffort={row.reasoningEffort} serviceTier={row.serviceTier} modelLabel={t.agentModel} reasoningEffortLabel={t.agentReasoningEffort} speedLabel={t.agentSpeed} standardSpeedLabel={t.agentStandardSpeed} fastSpeedLabel={t.agentFastSpeed} loadingLabel={t.agentCatalogLoading} failureLabel={t.agentCatalogFailed} retryLabel={t.retry} onRetry={() => onRetryModels(row.agent)} onDemand={onDemand} onOpen={() => { const agent = row.agent!; const pending = onEnsureModels?.(agent); if (row.model) { const load = () => onLoadModelParameters?.(agent, row.model!); if (pending) void pending.then(load); else load(); } }} onChooseModel={model => onLoadModelParameters?.(row.agent!, model)} disabled={state.saving} onChange={value => update(editSelection(row, value, metadata.entries[row.agent]?.runtimeFingerprint))} />}
    {executable && row.agent && (permissionModes.length > 0
      ? <AgentPermissionSelection value={row.managedExecutionPermission} supportedModes={permissionModes} label={t.agentPermissionMode} requestApprovalLabel={t.agentPermissionRequestApproval} approveForMeLabel={t.agentPermissionApproveForMe} fullAccessLabel={t.agentPermissionFullAccess} disabled={state.saving} onChange={value => update(editSelection(row, { managedExecutionPermission: value }, row.runtimeFingerprint))} />
      : <p role="status">{copy.managedExecutionPermissionUnavailable}</p>)}
    {status?.state === "unavailable" && <><span className="intent-selection__warning" title={copy.unavailable} role="img" aria-label={copy.unavailable}><WarningIcon size={16} /></span><SourceExplanation text={status.reason} locale={locale} /></>}
    {status && (status.state === "unknown" || status.state === "checking") && <small role="status">{status.state === "checking" ? copy.checking : copy.unknown}</small>}
  </div>;
  };
  const saveButton = <ActionButton purpose="advance" disabled={!dirty || !valid || revision === null || state.saving || conflict} onClick={() => void save()}>{copy.save}</ActionButton>;
  const resolution = projection?.resolutions?.[selected];
  const historicalResult = Boolean(historical || state.readError || projection?.connectionError);
  const current = !historicalResult && (projection?.connectionRevision === undefined || projection.connectionRevision === metadata.configurationRevision);
  const effective = current ? intentSelectionSummary(resolution?.selection, metadata, copy, t) : null;
  const pendingLabel = historicalResult ? copy.unknown : copy.checking;
  const explicit = Boolean(projection?.configuration.intents[selected]?.selection);
  const loadingError = state.readError ?? state.saveError;
  if (!draft) return <section className="agent-intents"><header className="agent-intents__heading"><h3>{copy.title}</h3>{saveButton}</header>{loadingError ? <ErrorProjection error={loadingError} locale={locale} compact /> : <p role="status">{copy.checking}</p>}<ActionButton purpose="assist" onClick={() => void state.refresh()}>{t.retry}</ActionButton></section>;
  return <section className="agent-intents" aria-label={copy.title}>
    <header className="agent-intents__heading"><h3>{copy.title}</h3>{dirty && <small>{copy.unsaved}</small>}{saveButton}</header>
    {(projection?.connectionDiagnostic || projection?.connectionError) && <ErrorProjection error={projection.connectionDiagnostic || projection.connectionError} locale={locale} compact
      {...(!projection.connectionDiagnostic ? { summary: t.agentRuntimeUnavailable } : {})} />}
    <div className="agent-intents__defaults">
      <header><strong>{copy.defaultTitle}</strong><IconButton purpose="entry" label={copy.add} disabled={state.saving} onClick={() => change({ ...draft, rows: [...draft.rows, blank()] })}><AddIcon size={16} /></IconButton></header>
      {!draft.rows.length && <p>{copy.empty}</p>}
      {draft.rows.map(row => <div className="agent-intents__default-row" key={row.key}>
        {rowControl(row, next => change({ ...draft, rows: draft.rows.map(value => value.key === row.key ? next : value) }), true, defaultStatus(row))}
        <IconButton purpose="destructive" className="agent-intents__remove" label={copy.remove} disabled={state.saving || (row.saved && complete(row, true) && !draft.rows.some(other => other.key !== row.key && complete(other, true)))} onClick={() => change({ ...draft, rows: draft.rows.filter(value => value.key !== row.key) })}><DeleteIcon size={16} /></IconButton>
      </div>)}
    </div>
    <div className="agent-intents__subagent-preference">
      <label htmlFor="subagent-model-preference">{copy.subagentPreference}</label>
      <p>{copy.subagentPreferenceDescription}</p>
      <input id="subagent-model-preference" type="range" min="0" max="2" step="1" list="subagent-model-preference-marks" value={subagentPreferences.indexOf(draft.subagentModelPreference)} disabled={state.saving} onChange={(event) => { const preference = subagentPreferences[Number(event.target.value)]; if (preference !== undefined) change({ ...draft, subagentModelPreference: preference }); }} aria-valuetext={copy.subagentPreferenceOptions[draft.subagentModelPreference]} />
      <datalist id="subagent-model-preference-marks"><option value="0" /><option value="1" /><option value="2" /></datalist>
      <div className="agent-intents__subagent-labels">{(["cost", "balanced", "capability"] as const).map((value) => <span key={value}>{copy.subagentPreferenceOptions[value]}</span>)}</div>
    </div>
    <div className="agent-intents__workspace">
      <div className="agent-intents__diagram">
        <div className="agent-intents__default-anchor">
          <strong>{copy.defaultTitle}</strong>
          <span>{draftDefaultSummary?.text ?? copy.empty}</span>
        </div>
        <svg className="agent-intents__branches" viewBox="0 0 800 46" preserveAspectRatio="none" aria-hidden="true">
          {intents.map((intent, index) => {
            const inherited = draft.nodes[intent].selection === null;
            return <path key={intent} d={intentBranch(index, intents.length)} data-inherit={inherited} data-selected={selected === intent} strokeDasharray={inherited ? undefined : "4 3"} />;
          })}
        </svg>
      <nav className="agent-intents__nodes" role="tablist" aria-label={copy.title}>
        {intents.map(intent => {
          const selection = draft.nodes[intent].selection;
          const primary = intent === "observe" && !draft.observation.independent;
          const mode = primary ? (locale === "zh-CN" ? "当前 Agent" : "Primary agent") : selection ? copy.custom : copy.inherit;
          const saved = projection?.resolutions?.[intent];
          const effective = primary ? null : dirty || !saved ? (intent === "observe" ? observationTarget : selection ?? draftDefault) : current ? saved.selection : null;
          const summary = intentSelectionSummary(effective, metadata, copy, t);
          return <button type="button" role="tab" id={`intent-tab-${intent}`} key={intent} ref={node => { buttons.current[intent] = node; }} className={`agent-intents__node${!selection ? " is-inherited" : ""}${selected === intent ? " is-active" : ""}`} data-inherit={selection === null} aria-selected={selected === intent} aria-label={primary ? `Observe ${mode}` : selection ? `${copy.labels[intent]} ${copy.custom}${summary ? ` ${summary.text}` : ""}` : `${copy.labels[intent]} ${copy.inherit}`} aria-describedby={summary ? `intent-summary-${intent}` : undefined} tabIndex={focused === intent ? 0 : -1} aria-controls={`intent-editor-${intent}`} onFocus={() => setFocused(intent)} onKeyDown={event => {
            const offset = event.key === "ArrowRight" || event.key === "ArrowDown" ? 1 : event.key === "ArrowLeft" || event.key === "ArrowUp" ? -1 : 0;
            const target = event.key === "Home" ? intents[0] : event.key === "End" ? intents[intents.length - 1] : offset ? intents[(intents.indexOf(intent) + offset + intents.length) % intents.length] : null;
            if (target) { event.preventDefault(); setFocused(target); buttons.current[target]?.focus(); }
          }} onClick={() => { setSelected(intent); setFocused(intent); }}>
            <strong>{copy.labels[intent]}</strong>
            <small className={`agent-intents__node-mode${selection ? " is-custom" : ""}`}>{mode}</small>
            {!primary && <div className="agent-intents__summary" id={`intent-summary-${intent}`}>{summary ? <><span>{summary.agent}</span><span>{summary.model}</span>{summary.options && <small>{summary.options}</small>}</> : <span>{!current ? pendingLabel : !dirty && saved?.rejections?.length ? copy.blocked : intent === "observe" ? copy.unavailable : copy.empty}</span>}</div>}
          </button>;
        })}
      </nav>
      </div>
      <div className="agent-intents__editors">
        {intents.map(intent => <div id={`intent-editor-${intent}`} key={intent} className="agent-intents__editor" role="tabpanel" aria-labelledby={`intent-tab-${intent}`} tabIndex={0} hidden={selected !== intent}>
          {intent === "observe" && <ObserveOptions zh={locale === "zh-CN"} value={draft.observation} disabled={state.saving}
            onChange={observation => {
              const custom = draft.nodes.observe.selection;
              if (!observation.independent && custom && !complete(custom, false)) {
                change({ ...draft, observation, nodes: { ...draft.nodes, observe: { ...draft.nodes.observe, selection: null } } });
              } else change({ ...draft, observation });
            }} />}
          {(intent !== "observe" || draft.observation.independent) && <>
          {selected === intent && resolution && <div className="agent-intents__resolution" aria-live="polite">
            <span>{copy.savedChoice} · {explicit ? copy.custom : copy.inherit}</span>
            {!current
              ? <strong>{pendingLabel}</strong>
              : <>
                <strong>{effective?.text ?? (resolution.rejections?.length || projection?.configuration.defaultSelections.length ? copy.blocked : copy.empty)}</strong>
                {resolution.rejections?.map((rejection, index) => {
                  const definition = metadata.definitions.find(candidate => candidate.adapter === rejection.agent);
                  return <div key={index}>
                    <span>{explicit ? copy.blocked : copy.skipped} · {definition?.name ?? rejection.agent} · {rejection.model} · {copy.reasons[rejection.reason]}</span>
                    {onRepair && definition && <ActionButton purpose="assist" onClick={event => {
                      const panel = event.currentTarget.closest<HTMLElement>('[role="tabpanel"]');
                      if (panel) onRepair(rejection.agent, panel);
                    }}>{copy.repair}</ActionButton>}
                  </div>;
                })}
              </>}
          </div>}
          <label className="agent-intents__inherit"><input type="checkbox" checked={!draft.nodes[intent].selection} disabled={state.saving} onChange={event => change({ ...draft, nodes: { ...draft.nodes, [intent]: { ...draft.nodes[intent], selection: event.target.checked ? null : blank() } } })} />{copy.inherit}</label>
          {draft.nodes[intent].selection && rowControl(draft.nodes[intent].selection!, next => change({ ...draft, nodes: { ...draft.nodes, [intent]: { ...draft.nodes[intent], selection: next } } }), executableIntent(intent), draft.nodes[intent].selection?.saved ? projection?.intentStatuses[intent] : undefined)}
          {intent === "observe" && observeUnavailable && <p className="agent-intents__notice" role="status">
            {locale === "zh-CN" ? "请选择已连接、支持请求批准的 Agent。独立观察不会使用完全访问权限。" : "Choose a connected agent that supports approval requests. Observe never runs with full access."}
          </p>}
          {allowsSubagents(intent) && <label><input type="checkbox" checked={draft.nodes[intent].preferSubagents} disabled={state.saving} onChange={event => change({ ...draft, nodes: { ...draft.nodes, [intent]: { ...draft.nodes[intent], preferSubagents: event.target.checked } } })} />{copy.preferSubagents}</label>}
          {intent === "execute" && <fieldset className="agent-intents__worker-continuation"><legend>{copy.workerContinuation}</legend>
            <label><input type="radio" name={`worker-continuation-${intent}`} checked={draft.nodes[intent].reuseWorker} disabled={state.saving} onChange={() => change({ ...draft, nodes: { ...draft.nodes, [intent]: { ...draft.nodes[intent], reuseWorker: true } } })} />{copy.workerReusePreferred}</label>
            <label><input type="radio" name={`worker-continuation-${intent}`} checked={!draft.nodes[intent].reuseWorker} disabled={state.saving} onChange={() => change({ ...draft, nodes: { ...draft.nodes, [intent]: { ...draft.nodes[intent], reuseWorker: false } } })} />{copy.workerNewEachRound}</label>
          </fieldset>}
          <label htmlFor={`intent-prompt-${intent}`}>{copy.prompt}</label>
          <textarea id={`intent-prompt-${intent}`} spellCheck={false} readOnly={state.saving} value={draft.nodes[intent].prompt} onChange={event => change({ ...draft, nodes: { ...draft.nodes, [intent]: { ...draft.nodes[intent], prompt: event.target.value } } })} />
          </>}
        </div>)}
      </div>
    </div>
    {dirty && !valid && <p className="agent-intents__notice">{copy.incomplete}</p>}
    {state.readError && <div className="agent-intents__read-error"><ErrorProjection error={state.readError} locale={locale} compact /><ActionButton purpose="assist" onClick={() => void state.refresh()}>{t.retry}</ActionButton></div>}
    {state.saveError && <><ErrorProjection error={state.saveError} locale={locale} compact /><p className="agent-intents__effective" role="status">{copy.saveFailedEffective(!current ? pendingLabel : effective?.text ?? (resolution?.rejections?.length ? copy.blocked : copy.empty))}</p><ActionButton purpose="assist" onClick={() => void state.refresh()}>{t.retry}</ActionButton></>}
    {conflict && <div role="alert"><p>{copy.conflict}</p><ActionButton purpose="assist" onClick={() => { setDraft(fromProjection(projection!)); setRevision(projection!.configuration.revision); setBaseline(configurationSignature(fromProjection(projection!))); }}>{copy.reload}</ActionButton></div>}
  </section>;
}
