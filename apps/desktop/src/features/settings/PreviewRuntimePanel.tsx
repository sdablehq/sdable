import { UnknownActionRequests } from "../actions/UnknownActionRequests";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { SettingsGroup } from "./SettingsGroup";
import { reportError } from "../../lib/errorReporting";
import { useEffect, useMemo, useRef, useState } from "react";
import { ActionButton } from "../../components/ui/ActionButton";
import { ActionGroup } from "../../components/ui/ActionGroup";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import { Dialog, DialogBody, DialogCloseButton } from "../../components/ui/Dialog";
import type { Translation } from "../../i18n/locales";
import { useStore } from "zustand";
import { useShallow } from "zustand/react/shallow";
import { useApplicationStore } from "../../state/application/useApplicationStore";
import { readBundleConfiguration, selectBundleConfiguration } from "../../state/application/bundleConfiguration";
import { readBundles } from "./PreviewBundlesPanel";
import { useProjectScope } from "../../state/project/useProjectStore";
import { emptyConfigurationRead, idleConfigurationOperation, readServiceCatalog, readRuntimeTargets, saveServiceConfiguration, saveRuntimeTargets, removeServiceConfiguration, removeServiceDependency, readServiceIntegration, applyServiceIntegration } from "../../state/project/serviceConfiguration";
import { commandOutcomeIsUnknown, toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import type { PreviewBundleStatus, ProjectServiceDefinition, ServiceConfigurationInput, ServiceBundleReference } from "../../types/runtime";
import { BundleConfigurationPanel } from "./BundleConfigurationPanel";
import { admitServiceConfigurationDescriptor } from "./serviceConfigurationDescriptor";
import type { ServiceConfigurationDescriptor } from "../../types/serviceConfiguration";
import { locales } from "../../i18n/locales";
import { WorkspaceDependencyGraph } from "./WorkspaceDependencyGraph";
import { StartupTestDialog } from "./StartupTestDialog";
import { StartupTestToolbar } from "./StartupTestToolbar";
import { useStartupTest } from "./useStartupTest";
import { WorkspacePreparationPanel } from "./WorkspacePreparationPanel";
import { beginActionRequest, closeAction, markActionResultKnown, markActionUnknown, readActionRequest, settleActionRequest } from "../actions/actionPresentation";
import { useUnsavedDraft } from "../../state/workspace/useWorkspaceStore";

type Props = { projectId: string; targetRefs: string[]; t: Translation; onChange: () => Promise<void>; active?: boolean; serviceRevision?: number; bundleRevision?: number };
type Template = { id: string; name: string; configuration: Record<string, unknown>; bundle: ServiceBundleReference };
const configurationAvailable = (bundle: PreviewBundleStatus) => bundle.installed && bundle.installedVersion != null;
type Draft = ServiceConfigurationInput & { id?: string; revision?: number; editorVersion?: string };

export function PreviewRuntimePanel(props: Props) {
  return <PreviewRuntimeEditor key={props.projectId} {...props} />;
}
function PreviewRuntimeEditor({ projectId, targetRefs, t, onChange, active = true, serviceRevision = 0, bundleRevision = 0 }: Props) {
  const scope = useProjectScope(projectId);
  const locale = t === locales["en-US"] ? "en-US" : "zh-CN";
  const serviceRead = useStore(scope.store, data => data.configuration.services);
  const targetRead = useStore(scope.store, data => data.configuration.targets);
  const createOperation = useStore(scope.store, data => data.configuration.operations["service:create"] ?? idleConfigurationOperation);
  const loading = serviceRead.loading || targetRead.loading || !serviceRead.loaded || !targetRead.loaded;
  const loadFailure = serviceRead.error ?? targetRead.error;
  const loadError = loadFailure == null ? null : toAppResponseError(loadFailure, t.unknownError);
  const services = serviceRead.value ?? [];
  const targets = targetRead.value ?? [];
  const bundleState = useApplicationStore(data => data.bundles);
  const bundles = bundleState.items;
  const templateReads = useApplicationStore(useShallow(data => data.bundles.items.map(bundle => selectBundleConfiguration(data, bundle.id, "templates"))));
  const preparedTemplates = useMemo(() => {
    let error: unknown = null;
    const templates = templateReads.flatMap(read => {
      const response = read?.value;
      if (!response || response.availability === "unavailable") return [];
      try { return (response.result as Omit<Template, "bundle">[]).map(template => ({ ...template, bundle: response.bundle })); }
      catch (failure) { error ??= failure; return []; }
    });
    return { templates, error };
  }, [templateReads]);
  const templates = preparedTemplates.templates;
  const bundleFailure = bundleState.error ?? templateReads.find(read => read?.error != null)?.error ?? preparedTemplates.error;
  const bundleError = bundleFailure == null ? null : toAppResponseError(bundleFailure, t.unknownError);

  const [draft, setDraft] = useState<Draft | null>(null);
  const [editorDirty, setEditorDirty] = useState(false);
  const [descriptor, setDescriptor] = useState<ServiceConfigurationDescriptor | null>(null);
  const schemaRead = useApplicationStore(data => draft ? selectBundleConfiguration(data, draft.bundleId, "schema") : null);
  const schemaBundle = schemaRead?.value?.availability === "unavailable" ? null : schemaRead?.value?.bundle;
  const editorCurrent = Boolean(schemaBundle && draft?.editorVersion === `${schemaBundle.version}:${schemaBundle.digest}`);
  const [error, setError] = useState<string | ApplicationCommandError | null>(null);
  const editorError = error ?? (schemaRead?.error != null ? toAppResponseError(schemaRead.error, t.unknownError) : null);
  const [localBusy, setBusy] = useState(false);
  const serviceOperation = useStore(scope.store, data => data.configuration.operations[draft?.id ? `service:save:${draft.id}` : "service:create"] ?? idleConfigurationOperation);
  const busy = localBusy || serviceOperation.pending;
  const [deleting, setDeleting] = useState<ProjectServiceDefinition | null>(null);
  const [targetRef, setTargetRef] = useState(targetRefs[0] ?? "HEAD");
  const generation = useRef(0);
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const nameInput=useRef<HTMLInputElement>(null);
  const focusPending=useRef(false);
  useEffect(()=>{if(draft && !busy && focusPending.current){focusPending.current=false;nameInput.current?.focus();}},[draft,busy]);
  const [preparing, setPreparing] = useState(false);
  const [editorOpen, setEditorOpen] = useState(false);
  useUnsavedDraft(projectId, "preview-runtime-draft", editorOpen && editorDirty);
  const [defaultEnabled, setDefaultEnabled] = useState(false);
  const [saveRequest, setSaveRequest] = useState(0);
  const [integrationService, setIntegrationService] = useState<ProjectServiceDefinition | null>(null);
  const [integrationOpen, setIntegrationOpen] = useState(false);
  const [saveState, setSaveState] = useState<"idle" | "saving" | "saved" | "failed">("idle");
  const saving = useRef(false);
  const integrationRead = useStore(scope.store, data => data.configuration.integrations[integrationService?.id ?? ""] ?? emptyConfigurationRead);
  const integration = integrationRead.value;
  const [editorKey, setEditorKey] = useState(0);
  const [testOpen, setTestOpen] = useState(false);
  const [testStep, setTestStep] = useState<"branch" | "execution">("branch");
  const test = useStartupTest(projectId, targetRef, `${serviceRevision}:${bundleRevision}:${services.map(value => value.revision).join()}:${targets.join()}`, t.unknownError, onChange);
  const closeEditor = () => { generation.current++; setDraft(null); setDescriptor(null); setSaveState("idle"); setEditorDirty(false); setEditorOpen(false); };

  useEffect(() => {
    void readServiceCatalog(scope, serviceRevision);
    void readRuntimeTargets(scope, serviceRevision);
  }, [scope, serviceRevision]);
  function refreshConfiguration() {
    void readServiceCatalog(scope, serviceRevision, true);
    void readRuntimeTargets(scope, serviceRevision, true);
  }

  useEffect(() => () => { generation.current++; }, [projectId]);

  useEffect(() => { void readBundles(); }, [bundleRevision]);
  useEffect(() => {
    for (const bundle of bundles.filter(configurationAvailable)) void readBundleConfiguration(bundle.id, "templates").catch(() => undefined);
  }, [bundles, bundleState.revision]);
  useEffect(() => {
    if (draft && editorOpen) void readBundleConfiguration(draft.bundleId, "schema").catch(() => undefined);
  }, [draft?.bundleId, editorOpen, bundles, bundleState.revision]);

  async function perform(action: () => Promise<void>) {
    setBusy(true);
    try { await action(); } catch {  }
    finally { if (mounted.current) setBusy(false); }
  }
  async function applyIntegration(serviceId: string, revision: string) {
    const commandId = crypto.randomUUID();
    setIntegrationOpen(false);
    beginActionRequest(scope, { projectId: scope.projectId, changeId: null, commandId, operation: "integratePreview" });
    try {
      await applyServiceIntegration(scope, serviceId, revision, commandId);
      markActionResultKnown(scope.projectId, commandId);
      void readActionRequest(scope.projectId, commandId).catch(reportError);
    } catch (error) {
      if (commandOutcomeIsUnknown(error)) {
        markActionUnknown(scope.projectId, commandId);
        void readActionRequest(scope.projectId, commandId).catch(reportError);
      } else {
        settleActionRequest(scope.projectId, commandId);
        closeAction(scope.projectId, commandId);
      }
      throw error;
    }
  }
  async function edit(value: Draft, refresh = false, dirty = false) {
    const current = ++generation.current;
    setEditorOpen(true); setDraft(value); setDescriptor(null); setEditorKey(key => key + 1);
    setBusy(true); setError(null);
    try {
      const response = await readBundleConfiguration(value.bundleId, "schema", refresh);
      if (current !== generation.current) return;
      if (response.availability === "unavailable") { setError(t.bundleConfigurationUnavailable); return; }
      const nextDescriptor = admitServiceConfigurationDescriptor(response.result);
      setSaveState("idle"); setSaveRequest(0); setEditorDirty(dirty); setEditorOpen(true); focusPending.current=true; setDraft({ ...value, editorVersion: `${response.bundle.version}:${response.bundle.digest}` }); setDescriptor(nextDescriptor);
    } catch (e) { reportError(e); if (current === generation.current) setError(toAppResponseError(e, t.unknownError)); }
    finally { if (current === generation.current) setBusy(false); }
  }
  async function selectTemplate(template: Template) {
    if (draft?.bundleId === template.bundle.id) return;
    const previousTemplateName = templates.find(value => value.bundle.id === draft?.bundleId && value.id === value.bundle.id)?.name;
    const name = !draft?.id && (!draft?.name || draft.name === previousTemplateName) ? template.name : draft?.name ?? template.name;
    await edit({ name, ...(draft?.id === undefined ? {} : { id: draft.id }), ...(draft?.revision === undefined ? {} : { revision: draft.revision }), bundleId: template.bundle.id, configuration: template.configuration }, false, draft !== null);
  }
  async function save(configuration: Record<string, unknown>) {
    if (!draft || saving.current || !editorCurrent) return;
    const operationKey = draft.id ? `service:save:${draft.id}` : "service:create";
    if (scope.store.getState().configuration.operations[operationKey]?.pending) return;
    saving.current = true;
    setSaveState("saving"); setBusy(true); setError(null);
    const current = generation.current;
    const { id, revision, editorVersion, ...envelope } = draft;
    try {
      const result = await saveServiceConfiguration(scope, { ...envelope, configuration }, id ? { id, revision: revision! } : undefined);
      if (current !== generation.current) return;
      setDraft({ id: result.id, revision: result.revision, name: result.name, bundleId: result.bundle.id, configuration: result.configuration, ...(editorVersion ? { editorVersion } : {}) });
      const currentTargets = scope.store.getState().configuration.targets.value ?? [];
      const nextTargets = defaultEnabled ? [...new Set([...currentTargets, result.id])] : currentTargets.filter(value => value !== result.id);
      setSaveState("saved");
      setEditorDirty(false);
      try {
        if (nextTargets.join() !== currentTargets.join()) await saveRuntimeTargets(scope, nextTargets);
      } catch (e) { if (current === generation.current) setError(toAppResponseError(e, t.unknownError)); }
      if (current === generation.current) void Promise.resolve().then(() => current === generation.current ? onChange() : undefined).catch(reportError);
    } catch (e) {

      if (current === generation.current) { setSaveState("failed"); setError(toAppResponseError(e, t.unknownError)); }
    } finally { if (current === generation.current) { saving.current = false; setBusy(false); } }
  }
  return <section className="preview-runtime-panel">
    <SettingsGroup title={t.startupItems} className="startup-items-group">
    {active && <UnknownActionRequests projectId={scope.projectId} locale={locale} />}
    {bundles.some(bundle => bundle.installed && bundle.installedVersion == null) && <p className="settings-supporting" role="status">{t.bundleConfigurationUnavailable}</p>}
    {loading && !loadError ? <p role="status" aria-busy="true">{t.workspaceSettingsLoading}</p> : loadError ? <ActionButton purpose="assist" onClick={refreshConfiguration}>{t.retry}</ActionButton> : <WorkspaceDependencyGraph services={services} targets={targets} busy={busy || test.running} t={t} testView={test.view} onInspect={service => void perform(async () => { setIntegrationService(service); setIntegrationOpen(true); await readServiceIntegration(scope, service.id, true); })} onSelect={value=>{setDefaultEnabled(targets.includes(value.id));void edit({ id: value.id, revision: value.revision, name: value.name, bundleId: value.bundle.id, configuration: value.configuration });}} onPrepare={()=>setPreparing(true)} onCreate={()=>{setEditorOpen(true);setDefaultEnabled(false);const template=templates.find(value=>value.id===value.bundle.id);if(template)void selectTemplate(template);}} onDisconnect={async(dependency,consumer)=>{
      await perform(async()=>{const service=services.find(value=>value.id===consumer)!; await removeServiceDependency(scope,service,dependency); await onChange();});
    }}><StartupTestToolbar t={t} view={test.view} running={test.running} busy={busy} hasTargets={targets.length > 0} onTest={() => { setTestStep("branch"); setTestOpen(true); }} onDetails={() => { setTestStep("execution"); setTestOpen(true); }} /></WorkspaceDependencyGraph>}
    </SettingsGroup>
    {active && preparing && <Dialog><section className="confirmation-card" role="dialog" aria-modal="true"><DialogCloseButton label={t.close} onClick={()=>setPreparing(false)}/><WorkspacePreparationPanel projectId={projectId} t={t} /></section></Dialog>}
    {test.error && !testOpen && <ErrorProjection error={test.error} />}
    {active && testOpen && <StartupTestDialog view={test.view} running={test.running} cancelling={test.cancelling} error={test.error} t={t} initialStep={testStep} targetRefs={targetRefs} targetRef={targetRef} onStart={target => { setTargetRef(target); void test.start(target); }} onClose={() => setTestOpen(false)} onCancel={() => { if (test.running) void test.cancel(); else setTestOpen(false); }} />}
    {active && editorOpen && <Dialog><section className="confirmation-card service-dialog" role="dialog" aria-modal="true"><div className="service-dialog__toolbar"><h2>{t.serviceConfiguration}</h2><DialogCloseButton label={t.close} disabled={busy} onClick={closeEditor}/></div>
      <div className="service-dialog__scroll">
        <fieldset className="service-dialog__types"><legend>{t.previewType}</legend>{templates.filter(value=>value.id===value.bundle.id).map(template=><label key={template.bundle.id}><input type="radio" name="preview-type" checked={draft?.bundleId===template.bundle.id} disabled={busy} onChange={()=>void selectTemplate(template)}/>{template.bundle.id}</label>)}</fieldset>
        {!templates.length && <p>{t.serviceInstallPreviewFirst}</p>}
        {draft && descriptor && <><label>{t.displayName}<input ref={nameInput} required value={draft.name} disabled={busy} onChange={e => {setDraft({ ...draft, name: e.target.value });setSaveState("idle");setEditorDirty(true);}} /></label>
        <BundleConfigurationPanel key={`${draft.bundleId}:${draft.editorVersion}:${editorKey}`} descriptor={descriptor} configuration={draft.configuration} locale={locale} t={t} saveRequest={saveRequest} saveState={saveState} disabled={busy || !editorCurrent} onDirty={()=>{setSaveState("idle");setEditorDirty(true);}} onSave={value => void save(value)} /></>}
      </div>
      {editorError && <ErrorProjection error={editorError}/>}
      {descriptor && !editorCurrent && <p role="status">{t.bundleConfigurationUnavailable}</p>}
      {error && !descriptor && draft && <ActionButton purpose="assist" disabled={busy} onClick={() => void edit(draft, true)}>{t.retry}</ActionButton>}
      <footer className="service-dialog__operations operation-view">
        <label><input type="checkbox" disabled={busy || !draft} checked={defaultEnabled} onChange={e=>{setDefaultEnabled(e.target.checked);setSaveState("idle");setEditorDirty(true);}}/>{t.environmentDefaultTarget}</label>
        <div className="service-dialog__operations-right"><div role="status" className="service-dialog__status">{saveState === "saving" ? t.serviceSaving : saveState === "saved" ? t.serviceSaved : ""}</div><ActionButton purpose="advance" disabled={busy || !draft || !descriptor || !editorCurrent || (!draft.id && createOperation.uncertain)} onClick={()=>{if(nameInput.current?.reportValidity())setSaveRequest(value=>value+1);}}>{t.save}</ActionButton></div>
      </footer>
      <div className="service-dialog__destructive"><ActionButton className="service-dialog__delete" purpose="remove" disabled={busy || !draft?.id} onClick={()=>draft?.id&&setDeleting(services.find(service => service.id === draft.id) ?? null)}>{t.delete}</ActionButton></div>
    </section></Dialog>}
    {loadError && <ErrorProjection error={loadError} />}
    {bundleError && <ErrorProjection error={bundleError} />}
    {integrationRead.error != null && <ErrorProjection error={toAppResponseError(integrationRead.error, t.unknownError)} />}
    {createOperation.uncertain && !draft?.id && <ErrorProjection error={toAppResponseError(createOperation.error, t.unknownError)} />}
      {active && integrationOpen && integration && integrationService && <Dialog>
        <section className="confirmation-card bundle-integration-review" role="dialog" aria-modal="true" aria-label={t.workspacePreviewIntegration}>
          <DialogCloseButton label={t.close} onClick={() => setIntegrationOpen(false)} />
          <h2>{t.workspacePreviewIntegration}</h2>
          <DialogBody>
            <EnvironmentCheckList checks={integration.checks} t={t} />
            {integration.changes.map(change => <pre key={change.path}>{change.patch}</pre>)}
          </DialogBody>
          {integration.status === "changesRequired" && <ActionButton purpose="manage" disabled={busy} onClick={() => void perform(() => applyIntegration(integrationService.id, integration.revision))}>{t.applyPreviewIntegration}</ActionButton>}
        </section>
      </Dialog>}
    {deleting && <Dialog><section className="confirmation-card" role="dialog" aria-modal="true" aria-label={t.deleteServiceTitle}><h2>{t.deleteServiceTitle}</h2><p>{t.deleteServiceDescription}</p><ActionGroup className="confirmation-actions"
      secondary={<ActionButton purpose="assist" disabled={busy} onClick={() => setDeleting(null)}>{t.cancel}</ActionButton>}
      primary={<ActionButton purpose="destructive" disabled={busy} onClick={() => void perform(async () => { await removeServiceConfiguration(scope, deleting.id); setDeleting(null); closeEditor(); void Promise.resolve().then(onChange).catch(reportError); })}>{t.delete}</ActionButton>} /></section></Dialog>}
  </section>;
}
