use super::*;
use sdable_core::error::{ErrorScope, ScopedError};
use sdable_core::preview_integration::PreviewIntegrationPlan as TauriPreviewIntegrationPlan;

pub(super) async fn tauri_service(
    state: &RegistryState,
    project_id: &ProjectId,
    service_id: &sdable_core::runtime::ServiceId,
) -> Result<sdable_core::runtime::ProjectServiceDefinition, ScopedError> {
    let app = state.app_handle.clone();
    let read_project = project_id.clone();
    let read_service = service_id.clone();
    let service =
        crate::control_plane::blocking::run("Tauri Preview service observation", move || {
            app.state::<RegistryState>()
                .runtime
                .snapshot(&read_project)
                .map_err(|error| ErrorScope::named("previewIntegrationService").capture(error))?
                .service(&read_project, &read_service)
                .ok_or_else(|| {
                    ErrorScope::named("previewIntegrationService")
                        .message("service is not configured")
                })
                .map_err(Into::into)
        })
        .await
        .map_err(|error| ErrorScope::named("previewIntegrationService").capture(error))?;
    if service.presentation
        != Some(sdable_core::runtime_instance::RuntimePresentationKind::NativeWindow)
    {
        return Err(ErrorScope::named("previewIntegrationService")
            .message("Service has no native Preview integration"));
    }
    service_material::resolve_current_service(state, &service)
        .await
        .map_err(|e| ErrorScope::named("previewIntegrationService").capture(e))
}

#[tauri::command(root = "crate")]
pub async fn inspect_tauri_preview_integration(
    state: State<'_, RegistryState>,
    project_id: String,
    service_id: String,
) -> Result<IntegrationCheckReport, crate::response::CommandError> {
    crate::command_error_scope!(
        "inspect_tauri_preview_integration",
        crate::response::AppError,
        async {
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)
                .map_err(|e| ErrorScope::named("projectNotRegistered").capture(e))?;
            let service_id = sdable_core::runtime::ServiceId::parse(service_id)
                .map_err(|e| ErrorScope::named("previewIntegrationService").message(e))?;
            let service = tauri_service(&state, &project_id, &service_id).await?;
            let root = registered_project_source(&state, &project_id)
                .map_err(|e| ErrorScope::named("previewIntegrationWorkspace").capture(e))?;
            build_integration(&state, &root, &service)
                .await
                .map(|(plan, _)| plan.into())
        }
    )
}

#[tauri::command(root = "crate")]
pub async fn apply_tauri_preview_integration(
    state: State<'_, RegistryState>,
    project_id: String,
    service_id: String,
    expected_revision: String,
    confirmation: bool,
    command_id: String,
) -> Result<IntegrationCheckReport, crate::response::CommandError> {
    crate::command_error_scope!(
        "apply_tauri_preview_integration",
        crate::response::AppError,
        async {
            if !confirmation {
                return Err(ErrorScope::named("previewIntegrationConfirmation")
                    .message("explicit confirmation is required before modifying the project"));
            }
            let project_id = ProjectId::from(project_id);
            ensure_registered_project(&state, &project_id)
                .map_err(|e| ErrorScope::named("projectNotRegistered").capture(e))?;
            let service_id = sdable_core::runtime::ServiceId::parse(service_id)
                .map_err(|e| ErrorScope::named("previewIntegrationService").message(e))?;
            let service = tauri_service(&state, &project_id, &service_id).await?;
            let root = registered_project_source(&state, &project_id)
                .map_err(|e| ErrorScope::named("previewIntegrationWorkspace").capture(e))?;
            if state
                .change
                .resume_project_files_request(
                    &project_id,
                    &command_id,
                    service_id.as_str(),
                    &expected_revision,
                )
                .map_err(|e| ErrorScope::named("previewIntegrationCommit").capture(e))?
            {
                return verify_integration(&state, &root, &service)
                    .await
                    .map(Into::into);
            }
            let (plan, mutations) = build_integration(&state, &root, &service).await?;
            if plan.revision != expected_revision {
                return Err(
                    ErrorScope::named("previewIntegrationStaleMaterial").message(
                        "Tauri Preview integration changed after it was reviewed; inspect it again",
                    ),
                );
            }
            state
                .change
                .apply_project_files(
                    project_id,
                    command_id,
                    service_id.as_str().to_owned(),
                    expected_revision,
                    mutations,
                )
                .map_err(|e| ErrorScope::named("previewIntegrationCommit").capture(e))?;
            verify_integration(&state, &root, &service)
                .await
                .map(Into::into)
        }
    )
}

async fn build_integration(
    state: &RegistryState,
    root: &std::path::Path,
    service: &sdable_core::runtime::ProjectServiceDefinition,
) -> Result<
    (
        TauriPreviewIntegrationPlan,
        Vec<sdable_core::action::commit::ProjectFileChange>,
    ),
    ScopedError,
> {
    crate::preview_integration::inspect(
        state.preview_providers.bundles(),
        service,
        &super::execution_readiness::node_execution_basis_async(state)
            .await
            .map_err(|e| ErrorScope::named("previewIntegrationPlannerUnavailable").capture(e))?
            .command,
        root,
    )
    .await
}

async fn verify_integration(
    state: &RegistryState,
    root: &std::path::Path,
    service: &sdable_core::runtime::ProjectServiceDefinition,
) -> Result<TauriPreviewIntegrationPlan, ScopedError> {
    let (plan, _) = build_integration(state, root, service).await?;
    if plan.status != "ready" {
        return Err(ErrorScope::named("previewIntegrationVerification").message(
            "Bundle validation failed after integration; applied files are retained for diagnosis",
        ));
    }
    Ok(plan)
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationCheckReport {
    #[serde(flatten)]
    plan: TauriPreviewIntegrationPlan,
    checks: Vec<sdable_core::checks::CheckItem>,
}
impl From<TauriPreviewIntegrationPlan> for IntegrationCheckReport {
    fn from(plan: TauriPreviewIntegrationPlan) -> Self {
        let checks = vec![crate::check_projection::condition(
            "integration",
            "Tauri Preview integration",
            plan.status == "ready",
            "integrationRequired",
            plan.reason
                .as_deref()
                .unwrap_or("Integration changes require explicit approval"),
        )];
        Self { plan, checks }
    }
}
