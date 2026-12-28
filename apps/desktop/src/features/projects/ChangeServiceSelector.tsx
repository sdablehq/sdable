import { SettingsIcon } from "../../components/ui/icons";
import { ActionButton } from "../../components/ui/ActionButton";
import { combineCheckReadErrors } from "./checkReadErrors";
import { ErrorProjectionList } from "../../components/ui/ErrorProjectionList";
import { EnvironmentCheckList } from "../../components/ui/EnvironmentCheckList";
import { useEffect, useMemo, useRef } from "react";
import { useStore } from "zustand";
import { useProjectScope } from "../../state/project/useProjectStore";
import { emptyConfigurationRead, idleConfigurationOperation, readServiceCatalog, readServiceReadiness, readServiceSelection, saveServiceSelection } from "../../state/project/serviceConfiguration";
import type { Translation } from "../../i18n/locales";
import { toAppResponseError, type ApplicationCommandError } from "../../lib/errors";
import { ErrorProjection } from "../../components/ui/ErrorProjection";
import type {
  ProjectServiceDefinition,
  ProjectServiceReadiness,
} from "../../types/runtime";

type ServiceSelectionFieldProps = {
  showHeading?: boolean;
  services: ProjectServiceDefinition[];
  readiness: ProjectServiceReadiness[];
  selectedServiceIds: string[];
  saving: boolean;
  t: Translation;
  onChange?: ((selectedServiceIds: string[]) => void) | undefined;
};

function ServiceSelectionField({ showHeading = true, services, readiness, selectedServiceIds, saving, t, onChange }: ServiceSelectionFieldProps) {
  const states = useMemo(() => new Map(readiness.map((item) => [item.serviceId, item])), [readiness]);
  if (services.length === 0) return null;
  return <section className="change-service-selector draft-description-field">
    {showHeading && <header className="draft-description-field__heading"><SettingsIcon size={17} aria-hidden="true" /><span>{t.services}</span></header>}
    <div className="change-service-selector__choices">{services.map((service) => {
      const state = states.get(service.id);
      const selected = selectedServiceIds.includes(service.id);
      return <label className="change-service-selector__choice" key={service.id} data-state={state?.ready ? "ready" : "attention"}>
        <input
          type="checkbox"
          checked={selected}
          disabled={!onChange || saving || (!state?.ready && !selected)}
          onChange={(event) => onChange?.(event.target.checked
            ? [...selectedServiceIds, service.id]
            : selectedServiceIds.filter((id) => id !== service.id))}
        />
        <span><strong>{service.name}</strong><small>{service.presentation ? `${service.presentation} preview` : t.serviceOnly}</small></span>
        {state && <EnvironmentCheckList checks={state.checks} t={t} compact />}
      </label>;
    })}</div>
  </section>;
}

type CatalogState = {
  services: ProjectServiceDefinition[];
  readiness: ProjectServiceReadiness[];
  error: ApplicationCommandError | null;
};

function useProjectServiceCatalog(projectId: string, unknownError: string, revision = 0): CatalogState {
  const scope = useProjectScope(projectId);
  const services = useStore(scope.store, data => data.configuration.services);
  const readiness = useStore(scope.store, data => data.configuration.readiness);
  useEffect(() => {
    void readServiceCatalog(scope, revision);
    void readServiceReadiness(scope, revision);
  }, [scope, revision]);
  const errors = [services.error, readiness.error].filter(error => error != null).map(error => toAppResponseError(error, unknownError));
  return { services: services.value ?? [], readiness: readiness.value ?? [], error: combineCheckReadErrors(errors) };
}

export function ChangeServiceSelector({ projectId, changeId, editable, t, onChange, serviceRevision = 0 }: {
  projectId: string;
  changeId: string;
  serviceRevision?: number;
  editable: boolean;
  t: Translation;
  onChange: () => void;
}) {
  const catalog = useProjectServiceCatalog(projectId, t.unknownError, serviceRevision);
  const scope = useProjectScope(projectId);
  const currentIdentity = useRef({ scope, changeId });
  currentIdentity.current = { scope, changeId };
  const mounted = useRef(true);
  useEffect(() => { mounted.current = true; return () => { mounted.current = false; }; }, []);
  const selectionRead = useStore(scope.store, data => data.configuration.selections[changeId] ?? emptyConfigurationRead);
  const operation = useStore(scope.store, data => data.configuration.operations[`selection:${changeId}`] ?? idleConfigurationOperation);
  const selection = selectionRead.value;
  const selectionLoaded = selectionRead.loaded;
  const saving = operation.pending;
  const failure = operation.error ?? selectionRead.error;
  const selectionError = failure == null ? null : toAppResponseError(failure, t.unknownError);
  useEffect(() => { void readServiceSelection(scope, changeId); }, [scope, changeId]);
  async function update(selectedServiceIds: string[]) {
    try {
      await saveServiceSelection(scope, changeId, selectedServiceIds, selection?.revision ?? 0);
      if (mounted.current && currentIdentity.current.scope === scope && currentIdentity.current.changeId === changeId) onChange();
    } catch {  }
  }

  return <>
    {selectionLoaded ? <ServiceSelectionField
      showHeading={false}
      services={catalog.services}
      readiness={catalog.readiness}
      selectedServiceIds={selection?.selectedServiceIds ?? []}
      saving={saving || !selectionLoaded}
      t={t}
      onChange={editable ? (ids) => void update(ids) : undefined}
    /> : <small>{t.changeServicesSelectionUnknown}</small>}
    <ErrorProjectionList errors={[catalog.error, selectionError]} fallback={t.unknownError} compact />
    {selectionError && <ActionButton purpose="assist" type="button" disabled={saving} onClick={() => { void readServiceSelection(scope, changeId, true); void readServiceCatalog(scope, 0, true); void readServiceReadiness(scope, 0, true); }}>{t.retry}</ActionButton>}
  </>;
}

export function NewChangeServiceSelector({ projectId, selectedServiceIds, saving, t, onChange }: {
  projectId: string;
  selectedServiceIds: string[];
  saving: boolean;
  t: Translation;
  onChange: (selectedServiceIds: string[]) => void;
}) {
  const catalog = useProjectServiceCatalog(projectId, t.unknownError);
  return <>
    <ServiceSelectionField {...catalog} selectedServiceIds={selectedServiceIds} saving={saving} t={t} onChange={onChange} />
    {catalog.error && <ErrorProjection error={catalog.error} compact />}
  </>;
}
