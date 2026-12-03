use super::*;
use crate::native_preview::{NativePermission, NativePermissions};
use sdable_core::error::ErrorInput;

#[derive(Default)]
pub(crate) struct NativePreviewSetup(pub tokio::sync::Mutex<()>);

#[tauri::command(root = "crate")]
pub(crate) async fn get_native_preview_permissions(
    app: tauri::AppHandle,
) -> Result<NativePermissionReport, crate::response::CommandError> {
    crate::command_error_scope!("get_native_preview_permissions", async {
        let (sender, receiver) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            let _ = sender.send(crate::native_preview::read_permissions());
        })
        .map_err(ErrorInput::source)?;
        let permissions = receiver.await.map_err(ErrorInput::source)??;
        Ok(NativePermissionReport {
            checks: permissions.checks(),
            permissions,
        })
    })
}

#[tauri::command(root = "crate")]
pub(crate) async fn request_native_preview_permission(
    app: tauri::AppHandle,
    permission: NativePermission,
) -> Result<(), crate::response::CommandError> {
    crate::command_error_scope!("request_native_preview_permission", async {
        let owner = app.state::<NativePreviewSetup>();
        let _operation = owner
            .0
            .try_lock()
            .map_err(|_| "Permission request is busy")?;
        let (sender, receiver) = tokio::sync::oneshot::channel();
        app.run_on_main_thread(move || {
            crate::native_preview::request_permission(permission);
            let _ = sender.send(());
        })
        .map_err(ErrorInput::source)?;
        receiver.await.map_err(ErrorInput::source)?;
        let mut command = std::process::Command::new("/usr/bin/open");
        command.arg(permission.settings_url());
        let output = crate::control_plane::process::output_with_timeout_async(
            command,
            Duration::from_secs(10),
            "native permission settings",
        )
        .await?;
        if !output.status.success() {
            return Err("Could not open macOS privacy settings".into());
        }
        Ok(())
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NativePermissionReport {
    #[serde(flatten)]
    permissions: NativePermissions,
    checks: Vec<sdable_core::checks::CheckItem>,
}
