use super::*;
use crate::managed_tilt::{ManagedTilt, TiltStatus};
use sdable_core::error::ErrorInput;

fn in_use(state: &RegistryState) -> Result<bool, ErrorInput> {
    Ok(control_plane::preview::occupied_component_ids(state)?.contains("tilt"))
}

#[tauri::command(root = "crate")]
pub async fn list_tilt(
    state: State<'_, RegistryState>,
) -> Result<TiltStatus, crate::response::CommandError> {
    crate::command_error_scope!("list_tilt", async {
        let owner_app = state.app_handle.clone();
        let owner = control_plane::blocking::run("Tilt owner observation", move || {
            ManagedTilt::for_state(&owner_app.state::<RegistryState>())
        })
        .await?;
        owner.report_status(false, in_use(&state)?).await
    })
}

#[tauri::command(root = "crate")]
pub async fn check_tilt(
    state: State<'_, RegistryState>,
) -> Result<TiltStatus, crate::response::CommandError> {
    crate::command_error_scope!("check_tilt", async {
        let owner_app = state.app_handle.clone();
        let (guard, owner, used) = control_plane::blocking::run("Tilt check owner", move || {
            let state = owner_app.state::<RegistryState>();
            let guard = state.preview_providers.bundles().service_guard(false)?;
            let owner = ManagedTilt::for_state(&state)?;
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
) -> Result<TiltStatus, crate::response::CommandError> {
    crate::command_error_scope!("install_tilt", async {
        let install_app = app.clone();
        let (guard, owner, used) = control_plane::blocking::run("Tilt install owner", move || {
            let state = install_app.state::<RegistryState>();
            let guard = state.preview_providers.bundles().service_guard(true)?;
            let owner = ManagedTilt::for_state(&state)?;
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
) -> Result<TiltStatus, crate::response::CommandError> {
    crate::command_error_scope!("uninstall_tilt", async {
        let uninstall_app = app.clone();
        let (guard, owner, used) =
            control_plane::blocking::run("Tilt uninstall owner", move || {
                let state = uninstall_app.state::<RegistryState>();
                let guard = state.preview_providers.bundles().service_guard(true)?;
                let owner = ManagedTilt::for_state(&state)?;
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

#[derive(serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CuaAction {
    Status,
    Install,
    Remove,
}

#[tauri::command(root = "crate")]
pub async fn manage_cua(
    state: State<'_, RegistryState>,
    action: CuaAction,
) -> Result<crate::managed_cua::Status, crate::response::CommandError> {
    crate::command_error_scope!("manage_cua", async {
        let owner = crate::managed_cua::ManagedCua::new(&state.management_root);
        let config = &state.application_configuration;
        let env = config.environment;
        let source = config.delivery.cua_archive.clone();
        let network = config.delivery.network();
        let tasks = crate::managed_component_delivery::DeliveryTasks::for_app(&state.app_handle)?;
        tasks
            .observe(
                "Manage CUA",
                sdable_core::error::ErrorScope::named("storageMaintenance"),
                async move {
                    if action == CuaAction::Install {
                        owner.install(env, source, network).await?;
                    }
                    control_plane::blocking::run("CUA installation status", move || {
                        if action == CuaAction::Remove {
                            owner.remove()?;
                        }
                        owner.status()
                    })
                    .await
                },
            )
            .await
    })
}
