use super::*;
use sdable_core::error::ErrorInput;
use sdable_core::initiative_plan::{
    InitiativeMemberRequest, InitiativePlanCreate, InitiativePlanRepository, InitiativePlanTarget,
    InitiativePlanUpdate,
};
use std::path::Path;

fn repository(
    state: &RegistryState,
    project: &ProjectId,
) -> Result<InitiativePlanRepository, ErrorInput> {
    let database = super::definition_instructions::project_database_path(state, project)?;
    InitiativePlanRepository::open(&database, project).map_err(ErrorInput::source)
}

pub(crate) fn resolve_base(
    git: &crate::git::GitSession,
    source: &Path,
    destination_ref: Option<String>,
) -> Result<(String, String), ErrorInput> {
    super::change_draft::resolve_change_ref(git, source, destination_ref)
}

pub(super) fn create_draft(
    database: &Path,
    project: &ProjectId,
    request_id: &str,
    title: &str,
    description: &str,
    target: &InitiativePlanTarget,
    destination_ref: &str,
    base_commit: &str,
    members: &[InitiativeMemberRequest],
    source_session: Option<&str>,
) -> Result<serde_json::Value, ErrorInput> {
    let repository =
        InitiativePlanRepository::open(database, project).map_err(ErrorInput::source)?;
    let draft = repository
        .create_draft(InitiativePlanCreate {
            request_id,
            title,
            description,
            target,
            destination_ref,
            base_commit,
            members,
            source_session,
        })
        .map_err(ErrorInput::source)?;
    serde_json::to_value(draft).map_err(ErrorInput::from)
}

pub(super) fn update_draft(
    database: &Path,
    project: &ProjectId,
    request_id: &str,
    initiative_id: &str,
    title: &str,
    description: &str,
    members: &[InitiativeMemberRequest],
) -> Result<serde_json::Value, ErrorInput> {
    let repository =
        InitiativePlanRepository::open(database, project).map_err(ErrorInput::source)?;
    let version = repository
        .update_draft(InitiativePlanUpdate {
            request_id,
            initiative_id,
            title,
            description,
            members,
        })
        .map_err(ErrorInput::source)?;
    serde_json::to_value(version).map_err(ErrorInput::from)
}

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn create_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    session_id: Option<String>,
    request_id: String,
    title: String,
    description: String,
    target: InitiativePlanTarget,
    destination_ref: Option<String>,
    members: Option<Vec<InitiativeMemberRequest>>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("create_initiative_plan_draft", async {
        crate::control_plane::blocking::run("create_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let database = super::definition_instructions::project_database_path(&state, &project)?;
            let source = registered_project_source(&state, &project)?;
            let (destination, base) = state
                .git
                .execute_sync(|git| resolve_base(git, &source, destination_ref))?;
            create_draft(
                &database,
                &project,
                &request_id,
                &title,
                &description,
                &target,
                &destination,
                &base,
                &members.unwrap_or_default(),
                session_id.as_deref(),
            )
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
#[allow(clippy::too_many_arguments)]
pub async fn update_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    request_id: String,
    initiative_id: String,
    title: String,
    description: String,
    members: Vec<InitiativeMemberRequest>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("update_initiative_plan_draft", async {
        crate::control_plane::blocking::run("update_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let database = super::definition_instructions::project_database_path(&state, &project)?;
            update_draft(
                &database,
                &project,
                &request_id,
                &initiative_id,
                &title,
                &description,
                &members,
            )
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    version_id: Option<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_plan_draft", async {
        crate::control_plane::blocking::run("read_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let draft = repository(&state, &project)?
                .read_draft(&initiative_id, version_id.as_deref())
                .map_err(ErrorInput::source)?;
            serde_json::to_value(draft).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn list_initiative_plan_drafts(
    state: State<'_, RegistryState>,
    project_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("list_initiative_plan_drafts", async {
        crate::control_plane::blocking::run("list_initiative_plan_drafts", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let drafts = repository(&state, &project)?
                .list_drafts()
                .map_err(ErrorInput::source)?;
            serde_json::to_value(drafts).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_plan_predecessors(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    direct_predecessors: Vec<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_plan_predecessors", async {
        crate::control_plane::blocking::run("read_initiative_plan_predecessors", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let ancestors = repository(&state, &project)?
                .read_predecessors(&initiative_id, &direct_predecessors)
                .map_err(ErrorInput::source)?;
            serde_json::to_value(ancestors).map_err(ErrorInput::from)
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn read_initiative_plan_baseline(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
    direct_predecessors: Vec<String>,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("read_initiative_plan_baseline", async {
        crate::control_plane::blocking::run("read_initiative_plan_baseline", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            let database = super::definition_instructions::project_database_path(&state, &project)?;
            let source = super::workspace_resolution::registered_project_source(&state, &project)?;
            let node = super::workspace_resolution::selected_node_command(&state)?;
            let resources = state.resource_dir.clone();
            state.git.execute_sync(|git| {
                super::predecessor_sync::read_baseline(
                    &super::predecessor_sync::BaselineInputs {
                        git,
                        source: &source,
                        database: &database,
                        project: &project,
                        resources: &resources,
                        node: node.as_deref(),
                    },
                    &initiative_id,
                    &direct_predecessors,
                )
            })
        })
        .await
    })
}

#[tauri::command(async, root = "crate")]
pub async fn abandon_initiative_plan_draft(
    state: State<'_, RegistryState>,
    project_id: String,
    initiative_id: String,
) -> Result<serde_json::Value, crate::response::CommandError> {
    let app = state.app_handle.clone();
    crate::command_error_scope!("abandon_initiative_plan_draft", async {
        crate::control_plane::blocking::run("abandon_initiative_plan_draft", move || {
            let state = app.state::<RegistryState>();
            let project = ProjectId::from(project_id);
            ensure_registered_project(&state, &project)?;
            repository(&state, &project)?
                .abandon_draft(&initiative_id)
                .map_err(ErrorInput::source)?;
            Ok(serde_json::json!({"kind":"abandoned","initiativeId":initiative_id}))
        })
        .await
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use sdable_core::initiative_plan::{InitiativeMemberInput, InitiativeMemberRequest};
    use sdable_core::session::SessionStore;

    fn fixture(directory: &tempfile::TempDir) -> (std::path::PathBuf, ProjectId) {
        let database = directory.path().join("project.sqlite3");
        let project = ProjectId::from("project:host-initiative".to_owned());
        let sessions = SessionStore::default();
        SessionStore::create_project_database(&database, &project, &sessions).unwrap();
        (database, project)
    }

    fn run_git(directory: &Path, args: &[&str]) -> String {
        let output = std::process::Command::new("git")
            .current_dir(directory)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    fn committed_repo() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        run_git(folder.path(), &["init"]);
        run_git(folder.path(), &["config", "user.name", "Fixture User"]);
        run_git(
            folder.path(),
            &["config", "user.email", "fixture@example.test"],
        );
        std::fs::write(folder.path().join("README.md"), "clean\n").unwrap();
        run_git(folder.path(), &["add", "README.md"]);
        run_git(folder.path(), &["commit", "-m", "initial"]);
        folder
    }

    fn plan_version(
        database: &Path,
        project: &ProjectId,
        request: &str,
        title: &str,
    ) -> (String, String) {
        use sdable_core::session::{
            DefinitionPlanRepository, DefinitionReviewBundle, ProjectPlanSubmission,
        };
        let review: DefinitionReviewBundle = serde_json::from_value(serde_json::json!({
            "version": 1, "locale": "en-US", "title": title,
            "description": format!("{title} intent"),
            "documents": {"proposal":"P","design":"D","tasks":"T","specs":[]}
        }))
        .unwrap();
        let version = DefinitionPlanRepository::open(database, project)
            .unwrap()
            .publish_project_submission(
                ProjectPlanSubmission {
                    request_id: request,
                    target: None,
                    review: &review,
                    material_commit: "commit:fixture",
                    source_ref: "refs/heads/main",
                    source_session: None,
                    source_turn: None,
                },
                || Ok(()),
                |_, _| {},
            )
            .unwrap();
        (version.plan_id, version.version_id)
    }

    fn plan_member(plan: &(String, String), depends_on: &[&str]) -> InitiativeMemberRequest {
        InitiativeMemberRequest {
            member: InitiativeMemberInput::Plan {
                plan_id: plan.0.clone(),
                version_id: plan.1.clone(),
            },
            depends_on: depends_on.iter().map(|item| (*item).to_owned()).collect(),
        }
    }

    #[test]
    fn create_and_update_flow_through_the_host_entry_points() {
        let directory = tempfile::tempdir().unwrap();
        let (database, project) = fixture(&directory);
        let plan_a = plan_version(&database, &project, "a", "Plan A");
        let plan_b = plan_version(&database, &project, "b", "Plan B");
        let created = create_draft(
            &database,
            &project,
            "create",
            "Goal",
            "Goal description",
            &InitiativePlanTarget::Create,
            "refs/heads/main",
            "commit:base",
            &[],
            None,
        )
        .unwrap();
        let initiative = created["initiativeId"].as_str().unwrap().to_owned();
        let updated = update_draft(
            &database,
            &project,
            "members",
            &initiative,
            "Goal",
            "Goal description",
            &[
                plan_member(&plan_a, &[]),
                plan_member(&plan_b, &[&plan_a.0]),
            ],
        )
        .unwrap();
        assert_eq!(updated["sequence"].as_i64(), Some(2));
        let read = repository_for(&database, &project)
            .read_draft(&initiative, None)
            .unwrap();
        assert_eq!(read.current.unwrap().members.len(), 2);
        let ancestors = repository_for(&database, &project)
            .read_predecessors(&initiative, &[plan_b.0])
            .unwrap();
        assert_eq!(ancestors.members.len(), 2);
        assert_eq!(ancestors.destination_ref, "refs/heads/main");
        assert_eq!(ancestors.base_commit, "commit:base");
    }

    fn repository_for(database: &Path, project: &ProjectId) -> InitiativePlanRepository {
        InitiativePlanRepository::open(database, project).unwrap()
    }

    #[test]
    fn host_resolves_the_destination_reference_to_a_fixed_commit() {
        let directory = committed_repo();
        let session = crate::git::test_session();
        let head = run_git(directory.path(), &["rev-parse", "HEAD"]);
        let (destination, base) =
            resolve_base(&session, directory.path(), Some("HEAD".into())).unwrap();
        assert_eq!(destination, "HEAD");
        assert_eq!(base, head);
        let (destination, base) = resolve_base(&session, directory.path(), None).unwrap();
        assert!(!destination.is_empty());
        assert_eq!(base, head);
    }

    #[test]
    fn list_and_abandon_use_the_host_entry_points() {
        let directory = tempfile::tempdir().unwrap();
        let (database, project) = fixture(&directory);
        let created = create_draft(
            &database,
            &project,
            "create",
            "Goal",
            "Goal",
            &InitiativePlanTarget::Create,
            "refs/heads/main",
            "commit:base",
            &[],
            None,
        )
        .unwrap();
        let initiative = created["initiativeId"].as_str().unwrap().to_owned();
        assert_eq!(
            repository_for(&database, &project)
                .list_drafts()
                .unwrap()
                .len(),
            1
        );
        repository_for(&database, &project)
            .abandon_draft(&initiative)
            .unwrap();
        assert!(
            repository_for(&database, &project)
                .list_drafts()
                .unwrap()
                .is_empty()
        );
    }
}
