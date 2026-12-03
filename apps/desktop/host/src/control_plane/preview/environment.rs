use crate::RegistryState;
use sdable_core::{
    ProjectId,
    authority::{AttemptId, ChangeId},
    error::{ErrorInput, ScopedError},
    evidence::review::{
        ReviewPreviewAvailability, ReviewPreviewConfiguredService, ReviewPreviewContext,
        ReviewPreviewSelection, ReviewPreviewSelectionSource, ReviewPreviewService,
    },
    runtime::{
        AttemptPreviewStatus, AttemptServiceBinding, ProjectServiceDefinition, RuntimeStore,
        ServiceRuntimeState,
    },
    runtime_instance::RuntimePresentationKind,
    session_context::OutputLocale,
};

pub(crate) fn for_attempt(
    state: &RegistryState,
    project: &ProjectId,
    change: &ChangeId,
    attempt: Option<&AttemptId>,
) -> ReviewPreviewContext {
    if !state.application_configuration.preview_enabled() {
        return ReviewPreviewContext {
            availability: ReviewPreviewAvailability::Unavailable,
            reason: None,
            diagnostic: None,
            services: Vec::new(),
            project_services: None,
            selection: None,
        };
    }
    let usage = match attempt
        .map(|attempt| state.runtime.observe_resources(project, attempt))
        .transpose()
    {
        Ok(usage) => usage.flatten(),
        Err(error) => {
            return unknown_from_error(
                sdable_core::error::ErrorScope::named("previewResourceManagementFailed")
                    .capture(error)
                    .into(),
            );
        }
    };
    match state.runtime.snapshot(project) {
        Ok(runtime) => {
            let providers = state.project_preview_providers(project);
            from_runtime(&runtime, project, change, attempt, |binding| {
                if usage.is_none() {
                    return Ok(None);
                }
                providers
                    .as_ref()
                    .map_err(|error| ErrorInput::message(error.clone()))?
                    .browser_view(binding)
            })
        }
        Err(error) => unknown_from_error(error),
    }
}

fn unknown_from_error(error: ErrorInput) -> ReviewPreviewContext {
    unknown_with_configuration(error, None)
}

fn unknown_with_configuration(
    error: ErrorInput,
    project_services: Option<Vec<ReviewPreviewConfiguredService>>,
) -> ReviewPreviewContext {
    ReviewPreviewContext {
        availability: ReviewPreviewAvailability::Unknown,
        reason: Some(error.as_error().to_string()),
        diagnostic: existing_diagnostic(&error),
        services: Vec::new(),
        project_services,
        selection: None,
    }
}

fn existing_diagnostic(error: &ErrorInput) -> Option<serde_json::Value> {
    error.find_source::<ScopedError>().map(|error| {
        serde_json::json!(crate::response::AppResponse::failure(
            OutputLocale::EnUs,
            error.clone(),
        ))
    })
}

pub(crate) fn from_runtime(
    runtime: &RuntimeStore,
    project: &ProjectId,
    change: &ChangeId,
    attempt: Option<&AttemptId>,
    web_view: impl Fn(&AttemptServiceBinding) -> Result<Option<serde_json::Value>, ErrorInput>,
) -> ReviewPreviewContext {
    use ReviewPreviewAvailability::{Available, Unavailable, Unknown};

    let project_services = runtime
        .services(project)
        .iter()
        .map(configured_service)
        .collect::<Vec<_>>();
    let basis = attempt.and_then(|attempt| runtime.runtime_basis(attempt));
    let (selection, configured) = if let Some(basis) = basis.as_ref() {
        if &basis.project_id != project
            || &basis.change_id != change
            || Some(&basis.attempt_id) != attempt
        {
            return unknown_with_configuration(
                "The recorded Attempt runtime basis belongs to another Project, Change, or Attempt."
                    .into(),
                Some(project_services),
            );
        }
        (
            ReviewPreviewSelection {
                source: ReviewPreviewSelectionSource::Frozen,
                selected_service_ids: basis.selected_service_ids.clone(),
                effective_services: basis
                    .effective_services
                    .iter()
                    .map(configured_service)
                    .collect(),
                basis_digest: Some(basis.digest.clone()),
            },
            basis.effective_services.clone(),
        )
    } else {
        let explicit = runtime.selection(change);
        let selection = match explicit {
            Some(selection)
                if &selection.project_id != project || &selection.change_id != change =>
            {
                return unknown_with_configuration(
                    "The Change service selection belongs to another Project or Change.".into(),
                    Some(project_services),
                );
            }
            Some(selection) if !selection.inherit_project_defaults => selection,
            _ if !runtime.default_service_ids(project).is_empty() => {
                return ReviewPreviewContext {
                    availability: Unknown,
                    reason: Some("The current Project default selection has not been resolved for this Attempt; current qualification is not observed.".into()),
                    diagnostic: None,
                    services: Vec::new(),
                    project_services: Some(project_services),
                    selection: None,
                };
            }
            _ => match runtime.effective_selection(project, change, None) {
                Ok(selection) => selection,
                Err(error) => {
                    return unknown_with_configuration(
                        ErrorInput::source(error),
                        Some(project_services),
                    );
                }
            },
        };
        let configured = match runtime.resolve_selection(&selection) {
            Ok(services) => services,
            Err(error) => {
                return unknown_with_configuration(
                    ErrorInput::source(error),
                    Some(project_services),
                );
            }
        };
        (
            ReviewPreviewSelection {
                source: ReviewPreviewSelectionSource::Resolved,
                selected_service_ids: selection.selected_service_ids,
                effective_services: configured.iter().map(configured_service).collect(),
                basis_digest: None,
            },
            configured,
        )
    };
    let projected = configured
        .into_iter()
        .map(|service| {
            let binding = basis.as_ref().and_then(|basis| {
                runtime
                    .binding(&basis.attempt_id, &service.id)
                    .filter(|binding| runtime.binding_is_current(binding))
            });
            let preview = binding
                .as_ref()
                .and_then(|binding| binding.preview.as_ref());
            let mut availability = binding_availability(binding.as_ref());
            let mut error = binding
                .as_ref()
                .and_then(|binding| binding.last_error.clone())
                .or_else(|| preview.and_then(|preview| preview.error.clone()));
            let mut diagnostic = binding
                .as_ref()
                .and_then(|binding| binding.diagnostic.clone())
                .or_else(|| preview.and_then(|preview| preview.diagnostic.clone()));
            if service.presentation == Some(RuntimePresentationKind::EmbeddedWeb)
                && availability == Available
            {
                match web_view(binding.as_ref().expect("ready binding")) {
                    Ok(view) => {
                        availability = if view.is_some_and(|view| {
                            view.get("frame").is_some_and(serde_json::Value::is_object)
                        }) {
                            Available
                        } else {
                            Unknown
                        };
                    }
                    Err(read_error) => {
                        diagnostic = existing_diagnostic(&read_error);
                        availability = if diagnostic.is_some() {
                            Unavailable
                        } else {
                            Unknown
                        };
                        error = Some(read_error.as_error().to_string());
                    }
                }
            }
            (
                ReviewPreviewService {
                    service_id: service.id.clone(),
                    name: service.name.clone(),
                    presentation: service.presentation,
                    state: binding.as_ref().map(|binding| binding.state),
                    availability,
                    error,
                    diagnostic,
                },
                availability,
            )
        })
        .collect::<Vec<_>>();
    let previews = projected
        .iter()
        .filter(|(service, _)| service.presentation.is_some())
        .collect::<Vec<_>>();
    let (availability, reason, diagnostic) = if previews.is_empty() {
        (
            Unavailable,
            Some(if basis.is_some() {
                "The frozen Attempt configuration contains no Preview-capable Service.".into()
            } else {
                "The resolved Change selection contains no Preview-capable Service.".into()
            }),
            None,
        )
    } else if previews.iter().any(|(_, status)| *status == Available) {
        (
            Available,
            Some(
                "The Host records a ready Preview for this Attempt; no new probe was performed."
                    .into(),
            ),
            None,
        )
    } else if previews.iter().all(|(_, status)| *status == Unavailable) {
        let service = &previews[0].0;
        (
            Unavailable,
            service.error.clone().or_else(|| {
                Some("The Host records failed Preview Services for this Attempt.".into())
            }),
            service.diagnostic.clone(),
        )
    } else {
        let service = &previews
            .iter()
            .find(|(_, status)| *status == Unknown)
            .expect("one Preview remains unknown")
            .0;
        let reason = if basis.is_none() {
            "Preview-capable Services are configured, but this Attempt has no frozen runtime facts; current observability is unknown."
        } else {
            match service.state {
                None | Some(ServiceRuntimeState::Pending | ServiceRuntimeState::Stopped) => {
                    "Preview-capable Services are configured but not recorded as running; current observability is unknown."
                }
                Some(ServiceRuntimeState::Starting) => {
                    "The Host records Preview startup in progress; current observability is unknown."
                }
                Some(ServiceRuntimeState::Stopping) => {
                    "The Host records Preview shutdown in progress; current observability is unknown."
                }
                _ => {
                    "The Host has no ready Preview observation for the configured Service; current observability is unknown."
                }
            }
        };
        (Unknown, Some(reason.into()), service.diagnostic.clone())
    };
    ReviewPreviewContext {
        availability,
        reason,
        diagnostic,
        services: projected.into_iter().map(|(service, _)| service).collect(),
        project_services: Some(project_services),
        selection: Some(selection),
    }
}

fn configured_service(service: &ProjectServiceDefinition) -> ReviewPreviewConfiguredService {
    ReviewPreviewConfiguredService {
        service_id: service.id.clone(),
        name: service.name.clone(),
        presentation: service.presentation,
    }
}

fn binding_availability(binding: Option<&AttemptServiceBinding>) -> ReviewPreviewAvailability {
    use ReviewPreviewAvailability::{Available, Unavailable, Unknown};
    let Some(binding) = binding else {
        return Unknown;
    };
    match binding.state {
        ServiceRuntimeState::Failed => Unavailable,
        ServiceRuntimeState::Ready => match binding.preview.as_ref().map(|preview| preview.state) {
            Some(AttemptPreviewStatus::Ready) => Available,
            Some(AttemptPreviewStatus::Failed) => Unavailable,
            _ => Unknown,
        },
        _ => Unknown,
    }
}

#[cfg(test)]
mod tests;
