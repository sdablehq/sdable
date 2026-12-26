use super::*;
use crate::base_component::{ComponentStatus, ManagedComponent};
use sdable_core::error::ErrorInput;

fn in_use(state: &RegistryState) -> Result<bool, ErrorInput> {
    Ok(control_plane::preview::occupied_component_ids(state)?.contains("tilt"))
}

#[tauri::command(root = "crate")]
pub async fn list_tilt(
    state: State<'_, RegistryState>,
) -> Result<ComponentStatus, crate::response::CommandError> {
    crate::command_error_scope!("list_tilt", async {
        let owner_app = state.app_handle.clone();
        let owner = control_plane::blocking::run("Tilt owner observation", move || {
            ManagedComponent::tilt_for_state(&owner_app.state::<RegistryState>())
        })
        .await?;
        owner.report_status(false, in_use(&state)?).await
    })
}

#[tauri::command(root = "crate")]
pub async fn check_tilt(
    state: State<'_, RegistryState>,
) -> Result<ComponentStatus, crate::response::CommandError> {
    crate::command_error_scope!("check_tilt", async {
        let owner_app = state.app_handle.clone();
        let (guard, owner, used) = control_plane::blocking::run("Tilt check owner", move || {
            let state = owner_app.state::<RegistryState>();
            let guard = state.preview_providers.bundles().service_guard(false)?;
            let owner = ManagedComponent::tilt_for_state(&state)?;
            let used = in_use(&state)?;
            Ok((guard, owner, used))
        })
        .await?;
        let _guard = guard;
        owner.report_status(true, used).await
    })
}

#[tauri::command(root = "crate")]
pub async fn install_tilt(
    app: tauri::AppHandle,
) -> Result<ComponentStatus, crate::response::CommandError> {
    crate::command_error_scope!("install_tilt", async {
        let install_app = app.clone();
        let (guard, owner, used) = control_plane::blocking::run("Tilt install owner", move || {
            let state = install_app.state::<RegistryState>();
            let guard = state.preview_providers.bundles().service_guard(true)?;
            let owner = ManagedComponent::tilt_for_state(&state)?;
            let used = in_use(&state)?;
            Ok((guard, owner, used))
        })
        .await?;
        if used {
            return Err(
                "Tilt is referenced by an unsettled Service; stop or recover it before installing"
                    .into(),
            );
        }
        owner.install(guard).await
    })
}

#[tauri::command(root = "crate")]
pub async fn uninstall_tilt(
    app: tauri::AppHandle,
) -> Result<ComponentStatus, crate::response::CommandError> {
    crate::command_error_scope!("uninstall_tilt", async {
        let uninstall_app = app.clone();
        let (guard, owner, used) =
            control_plane::blocking::run("Tilt uninstall owner", move || {
                let state = uninstall_app.state::<RegistryState>();
                let guard = state.preview_providers.bundles().service_guard(true)?;
                let owner = ManagedComponent::tilt_for_state(&state)?;
                let used = in_use(&state)?;
                Ok((guard, owner, used))
            })
            .await?;
        if used {
            return Err("Tilt is referenced by an unsettled Service; stop or recover it before uninstalling".into());
        }
        owner.uninstall(guard).await
    })
}

#[tauri::command(root = "crate")]
pub async fn manage_cua(
    state: State<'_, RegistryState>,
    action: crate::base_component::Action,
) -> Result<ComponentStatus, crate::response::CommandError> {
    crate::command_error_scope!("storageMaintenance", async {
        ManagedComponent::cua_for_state(&state)?
            .shared_operation(action)
            .await
    })
}

#[tauri::command(root = "crate")]
pub async fn manage_kata(
    state: State<'_, RegistryState>,
    action: crate::base_component::Action,
) -> Result<Option<ComponentStatus>, crate::response::CommandError> {
    crate::command_error_scope!("storageMaintenance", async {
        if !crate::base_component::kata::SUPPORTED {
            return Ok(None);
        }
        let owner = ManagedComponent::kata_for_state(&state)?;
        if action == crate::base_component::Action::Install {
            let roots = state
                .project_data
                .lock()
                .map_err(|_| "Project data lock poisoned")?
                .values()
                .filter(|data| data.is_active())
                .map(|data| data.paths.resources.join("runtime"))
                .collect();
            return owner.install_kernel(roots).await.map(Some);
        }
        owner.shared_operation(action).await.map(Some)
    })
}
