use super::*;
use crate::git::lfs::{Inventory, Request};
use sdable_core::error::ErrorInput;
use std::collections::HashMap;
use std::sync::{
    Arc, LazyLock, Mutex,
    atomic::{AtomicBool, Ordering},
};
use tauri_plugin_dialog::DialogExt;

type Transfers = HashMap<(String, String), Arc<AtomicBool>>;
static ACTIVE: LazyLock<Mutex<Transfers>> = LazyLock::new(Default::default);
struct Ticket((String, String));
impl Drop for Ticket {
    fn drop(&mut self) {
        if let Ok(mut active) = ACTIVE.lock() {
            active.remove(&self.0);
        }
    }
}

#[tauri::command(root = "crate")]
pub async fn project_resources(
    app: tauri::AppHandle,
    project_id: String,
    request: Request,
    progress: tauri::ipc::Channel<u64>,
) -> Result<Option<Inventory>, crate::response::CommandError> {
    crate::command_error_scope!("project_resources", async {
        let request = request.with_progress(move |bytes| {let _ = progress.send(bytes);});
        let key = (
            project_id.clone(),
            request.request_id.clone().unwrap_or_default(),
        );
        if request.action == "cancel" {
            if let Some(stop) = ACTIVE
                .lock()
                .map_err(|_| "Transfer list unavailable")?
                .get(&key)
            {
                stop.store(true, Ordering::Release);
            }
            return Ok(None);
        }
        let stop = Arc::new(AtomicBool::new(false));
        let ticket = if matches!(request.action.as_str(), "upload" | "download") {
            let mut active = ACTIVE.lock().map_err(|_| "Transfer list unavailable")?;
            if key.1.is_empty() || active.keys().any(|pair| pair.0 == project_id) {
                return Err("A transfer is already active for this project".into());
            }
            active.insert(key.clone(), stop.clone());
            Some(Ticket(key))
        } else {
            None
        };
        let chosen = if matches!(request.action.as_str(), "import" | "export" | "exportRetained") {
            let chooser = app.dialog().file();
            let picked = if request.action == "import" {
                chooser.blocking_pick_file()
            } else {
                chooser.blocking_save_file()
            };
            let Some(picked) = picked else {
                return Ok(None);
            };
            Some(picked.into_path().map_err(ErrorInput::source)?)
        } else {
            None
        };
        let git = app.state::<RegistryState>().git.clone();
        git.execute("Project file resources", move |git| {
            let _ticket = ticket;
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            let source = registered_project_source(&state, &project)?;
            if let Some(id) = request.change_id.as_deref() {
                let change_id = sdable_core::authority::ChangeId::from(id.to_owned());
                let change = state.change.authority.read_owned(&project, |authority| {
                    authority
                        .change(&project, &change_id)
                        .map_err(ErrorInput::from)
                })?;
                if request.revision != Some(change.revision) {
                    return Err("The change has been updated".into());
                }
                let workspace = if request.action=="list" {
                    super::workspace_resolution::change_workspace_for(git,&source,&change,crate::git::WorkspaceUse::Working)?
                } else {
                    super::workspace_resolution::verified_change_workspace(git,&source,&change)?
                };
                if request.action == "summary" {
                    let base = change
                        .workspace
                        .base_head
                        .as_deref()
                        .ok_or("No workspace base")?;
                    let candidate = || -> Result<String, ErrorInput> {
                        let digest=git.material_fingerprint(&workspace.path).map_err(ErrorInput::source)?;
                        match &change.attempt_id {
                            Some(attempt) => super::attempt_verification_basis(&state,&project,attempt,digest),
                            None => Ok(digest),
                        }
                    };
                    let before=candidate()?;
                    if change.candidate_basis.as_ref().is_some_and(|approved|approved!=&before) {
                        return Err("Candidate changed. Refresh the acceptance checks.".into());
                    }
                    let summary=git.resource_summary(&workspace.path, base).map_err(ErrorInput::source)?;
                    if !summary.files.is_empty() && candidate()?!=before {
                        return Err("Files changed while preparing the acceptance summary.".into());
                    }
                    return Ok(Some(summary));
                }
                if !matches!(
                    request.action.as_str(),
                    "list" | "download" | "import" | "export" | "retain" | "fill"
                ) {
                    return Err("Unsupported workspace action".into());
                }
                return git
                    .resource_action(&workspace.path, &request, chosen.as_deref(), stop)
                    .map(Some)
                    .map_err(ErrorInput::source);
            }
            git.resource_action(&source, &request, chosen.as_deref(), stop)
                .map(Some)
                .map_err(ErrorInput::source)
        })
        .await
    })
}
