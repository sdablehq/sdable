use super::*;
use std::fs::File;

#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Action {
    Status,
    Check,
    Install,
    Remove,
}

impl ManagedComponent {
    pub(super) fn lock(&self, exclusive: bool) -> Result<File, ErrorInput> {
        if !matches!(self.kind, Kind::Cua | Kind::Kata) {
            return Err("Component does not use a shared file lock".into());
        }
        fs::create_dir_all(&self.root)?;
        native_filesystem::directory_identity(&self.root)?;
        let lock = native_filesystem::open_lock(&self.root.join("use.lock"), false)?;
        if exclusive {
            lock.try_lock()
        } else {
            lock.try_lock_shared()
        }
        .map_err(|_| "Component is in use or being updated")?;
        Ok(lock)
    }
    pub(crate) async fn shared_operation(
        &self,
        action: Action,
    ) -> Result<ComponentStatus, ErrorInput> {
        let owner = self.clone();
        let (guard, used) =
            crate::control_plane::blocking::run("Shared component admission", move || {
                if matches!(action, Action::Install | Action::Remove) {
                    return owner.lock(true).map(|lock| (Some(lock), false));
                }
                if !owner.root.try_exists()? {
                    return Ok((None, false));
                }
                Ok((None, owner.lock(true).is_err()))
            })
            .await?;
        match action {
            Action::Install => {
                self.install_guarded(guard.ok_or("Component is in use")?)
                    .await
            }
            Action::Remove => {
                self.uninstall_guarded(guard.ok_or("Component is in use")?)
                    .await
            }
            Action::Status | Action::Check => {
                self.report_status(action == Action::Check, used).await
            }
        }
    }
}
