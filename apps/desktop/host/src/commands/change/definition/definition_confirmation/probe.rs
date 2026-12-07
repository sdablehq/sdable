use crate::*;
use sdable_core::{
    action::ActionExecution,
    authority::{ChangeId, CommandId, CreateChangeInput, Stage},
    session::{AgentSession, AgentTurnStatus, DefinitionReviewBundle, SessionStore, TurnId},
    session_context::OutputLocale,
};
use serde_json::{Value, json};
use std::{fs, path::Path};
use tauri::Listener;

#[path = "probe/orchestration_agent.rs"]
mod orchestration_agent;
#[path = "probe/orchestration_closeout.rs"]
mod orchestration_closeout;
#[path = "probe/plan_material_exit.rs"]
mod plan_material_exit;
#[path = "probe/project_close.rs"]
mod project_close;
#[path = "probe/reviewer_resume.rs"]
mod reviewer_resume;
#[path = "probe/round_progress.rs"]
mod round_progress;
#[path = "probe/stage_tools.rs"]
mod stage_tools;
#[path = "probe/work_round_resume.rs"]
mod work_round_resume;
#[path = "probe/work_round_start.rs"]
mod work_round_start;
#[path = "probe/worker_play_recovery.rs"]
mod worker_play_recovery;

#[path = "probe/executor_wait.rs"]
mod executor_wait;

#[path = "probe/new_worker_failure.rs"]
mod new_worker_failure;

#[path = "probe/retained_draft_creation.rs"]
mod retained_draft_creation;

pub fn run_retained_draft_creation() {
    run_probe(retained_draft_creation::run);
}

pub fn run_new_worker_failure() {
    run_probe(new_worker_failure::run);
}

pub fn run_executor_wait() {
    let mut args = std::env::args_os().skip(2);
    if let Some(phase) = args.next() {
        let root = PathBuf::from(args.next().expect("isolated executor wait root"));
        assert!(args.next().is_none());
        match phase.to_str() {
            Some("dispatch") => run_probe_at(&root, executor_wait::dispatch),
            Some("resume") => run_probe_at(&root, executor_wait::resume),
            _ => panic!("unknown executor wait phase"),
        }
        return;
    }
    let root = tempfile::tempdir().unwrap();
    for phase in ["dispatch", "resume"] {
        let phase_root = root.path().join(phase);
        fs::create_dir_all(&phase_root).unwrap();
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--executor-wait", phase])
            .arg(&phase_root)
            .status()
            .unwrap();
        assert!(status.success(), "executor wait {phase}: {status}");
    }
}

pub fn run_revision_metadata() {
    run_probe(stage_tools::run_revision_metadata);
}

pub fn run_ready_retry() {
    run_probe(stage_tools::run_ready_retry);
}

#[path = "probe/worker_failure.rs"]
mod worker_failure;

pub fn run_worker_failure() {
    run_probe(worker_failure::run);
}

pub fn run_reviewer_resume() {
    run_probe(reviewer_resume::run);
}

pub fn run_work_round_resume() {
    run_probe(work_round_resume::run);
}

pub fn run_worker_play_recovery() {
    worker_play_recovery::run();
}

#[path = "probe/human_start_ready.rs"]
mod human_start_ready;

pub fn run_human_start_ready() {
    run_probe(human_start_ready::run);
}

pub fn run_work_round_start() {
    run_probe(work_round_start::run);
}

pub fn run_first_work_round_start() {
    run_probe(worker_play_recovery::run_first_start);
}

pub fn run_work_round_definition_revisions() {
    run_probe(round_progress::run_definition_revisions);
}

#[path = "probe/ready_destination.rs"]
mod ready_destination;

pub fn run_ready_destination() {
    run_probe(ready_destination::run);
}

#[path = "probe/stop_history.rs"]
mod stop_history;

pub fn run_stop_history() {
    run_probe(stop_history::run);
}

pub fn run_round_progress() {
    run_probe(round_progress::run);
}

pub fn run_project_close_turn_journal() {
    project_close::run();
}

pub fn run_orchestration_agent() {
    run_probe(|app, root, _| orchestration_agent::run(app, root));
}

pub fn run_orchestration_closeout() {
    let mode = std::env::args()
        .nth(2)
        .expect("orchestration closeout mode");
    run_probe(|app, root, _| orchestration_closeout::run(app, root, &mode));
}

pub fn run_plan_material_exit(retry: bool) {
    run_probe(|app, root, _| plan_material_exit::run(app, root, retry));
}

fn git(path: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().into()
}
fn print_record(kind: &str, value: impl Serialize) {
    println!("{}", json!({"observation": kind, "value": value}));
}
fn plan() -> DefinitionReviewBundle {
    let mut specs = vec![];
    for capability in ["probe-alpha", "probe-beta"] {
        specs.push(json!({"capability":capability,"content":format!("## ADDED Requirements\n\n### Requirement: {capability} marker\nThe system SHALL display the {capability} marker.\n\n#### Scenario: Marker visible\n- **WHEN** the user opens the marker\n- **THEN** the {capability} marker is visible\n")}));
    }
    serde_json::from_value(json!({"version":1,"locale":"en-US","title":"Command recovery probe","description":"Observe exact Definition save recovery","documents":{
        "proposal":"## Why\n\nProve the original save command.\n\n## What Changes\n\n- Display two markers.\n\n## Capabilities\n\n### New Capabilities\n- `probe-alpha`: alpha marker.\n- `probe-beta`: beta marker.\n\n## Impact\n\nOnly the isolated probe.\n",
        "design":"## Context\n\nUse the original save owner.\n\n## Goals / Non-Goals\n\nTwo markers only.\n\n## Decisions\n\nKeep exact command identity.\n\n## Risks / Trade-offs\n\nNo production data.\n",
        "tasks":"## 1. Work\n\n- [ ] Display the alpha marker.\n- [ ] Display the beta marker.\n", "specs":specs
    }})).unwrap()
}
struct Fixture {
    project: Project,
    database: PathBuf,
    commit: String,
}
impl Fixture {
    fn new(state: &RegistryState, root: &Path) -> Self {
        let fixture = Self::new_inactive(state, root);
        crate::project_data::activate(state, &fixture.project).unwrap();
        fixture
    }

    fn new_inactive(state: &RegistryState, root: &Path) -> Self {
        let source = root.join("source");
        fs::create_dir_all(source.join("openspec/specs")).unwrap();
        fs::write(source.join("openspec/config.yaml"), "schema: spec-driven\n").unwrap();
        fs::write(source.join(".gitignore"), ".sdable/\n").unwrap();
        git(&source, &["init", "-b", "main"]);
        git(&source, &["config", "user.name", "Command Probe"]);
        git(&source, &["config", "user.email", "probe@example.invalid"]);
        git(&source, &["add", "."]);
        git(&source, &["commit", "-m", "isolated fixed source"]);
        Self::register_inactive(state, &source)
    }

    fn register(state: &RegistryState, source: &Path) -> Self {
        let fixture = Self::register_inactive(state, source);
        crate::project_data::activate(state, &fixture.project).unwrap();
        fixture
    }

    fn register_inactive(state: &RegistryState, source: &Path) -> Self {
        let commit = git(source, &["rev-parse", "HEAD"]);
        let project = state
            .git
            .execute_sync(|git| {
                crate::commands::project_semantics_registry::project_registration::prepare_registration_resources(
                    git,
                    source,
                    &state.management_root,
                    true,
                    false,
                )
                .map_err(sdable_core::error::ErrorInput::from)
            })
            .unwrap();
        crate::project_data::prepare_new(&project).unwrap();
        {
            let mut current = state.registry.lock().unwrap();
            let mut next = current.clone();
            next.register(project.clone()).unwrap();
            current.commit(next).unwrap();
        }
        let database = sdable_core::project_storage::ProjectDataPaths::for_project(&project)
            .unwrap()
            .database;
        Self {
            project,
            database,
            commit,
        }
    }
    fn reopen(&self, state: &RegistryState) {
        let closed = crate::project_data::retire_fixture_data(state, &self.project.id).unwrap();
        drop(closed);
        crate::project_data::activate(state, &self.project).unwrap();
    }
}
fn select_node(state: &RegistryState, node: &Path) {
    let mut current = state.node_runtime_configuration.lock().unwrap();
    let mut next = current.clone();
    next.add_and_select(node.to_owned());
    current.commit(next).unwrap();
}
#[path = "probe/change_delete.rs"]
mod change_delete;

pub fn run_change_delete() {
    let mut args = std::env::args_os().skip(2);
    if let Some(phase) = args.next() {
        let root = PathBuf::from(args.next().expect("isolated Delete probe root"));
        assert!(args.next().is_none());
        match phase.to_str() {
            Some("delete") => run_probe_at(&root, change_delete::delete),
            Some("reopen") => run_probe_at(&root, change_delete::reopen),
            Some("membership") => run_probe_at(&root, change_delete::membership),
            _ => panic!("unknown Delete probe phase"),
        }
        return;
    }
    let root = tempfile::tempdir().unwrap();
    for phase in ["delete", "reopen"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--change-delete", phase])
            .arg(root.path())
            .status()
            .unwrap();
        assert!(status.success(), "Delete probe {phase}: {status}");
    }
}

pub fn run_accept_cleanup() {
    run_probe(|app, root, _node| {
        let state = app.state::<RegistryState>();
        let fixture = Fixture::new(&state, root);
        crate::commands::acceptance_execution::cleanup_probe::run(app, root, &fixture.project.id);
        crate::commands::acceptance_execution::diagnostic_probe::run(app, root, &fixture.project)
    });
}

pub fn run_stage_tool_admission() {
    run_probe(stage_tools::run);
}

pub fn run_ready_handoff_probe() {
    use stage_tools::ready_handoff;
    let mut args = std::env::args_os().skip(2);
    if let Some(phase) = args.next() {
        let root = PathBuf::from(args.next().expect("isolated Ready handoff root"));
        assert!(args.next().is_none());
        match phase.to_str() {
            Some("dispatch") => run_probe_at(&root, ready_handoff::dispatch),
            Some("reopen") => run_probe_at(&root, ready_handoff::reopen),
            _ => panic!("unknown Ready handoff phase"),
        }
        return;
    }
    let root = tempfile::tempdir().unwrap();
    for phase in ["dispatch", "reopen"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--ready-handoff", phase])
            .arg(root.path())
            .status()
            .unwrap();
        assert!(status.success(), "Ready handoff {phase}: {status}");
    }
}

fn run_probe(cases: impl FnOnce(&tauri::AppHandle, &Path, &Path)) {
    let root = tempfile::tempdir().unwrap();
    run_probe_at(root.path(), cases);
}

fn run_probe_at(root: &Path, cases: impl FnOnce(&tauri::AppHandle, &Path, &Path)) {
    let resources =
        PathBuf::from(std::env::var("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES"));
    let node = PathBuf::from(std::env::var("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE"));
    let mut context = crate::app_bootstrap::application_context();
    context.config_mut().app.windows.clear();
    let app = tauri::Builder::default()
        .manage(Arc::new(
            crate::control_plane::exit::ExitCoordinator::default(),
        ))
        .build(context)
        .unwrap();
    let application = root.join("application");
    crate::runtime_log::host_diagnostics::install(
        root.join("diagnostics"),
        "isolated-command-probe",
    )
    .unwrap();
    let diagnostic_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        eprintln!("{info}");
        diagnostic_hook(info);
    }));
    assert!(app.manage(crate::startup::StartupDiagnostics::default()));
    let git = crate::git::Git::application(
        crate::control_plane::process::command_executor_for_cleanup(),
        resources.clone(),
    );
    let opened = crate::application_storage::open_application_with_git(
        &application,
        &git,
        &mut |_| Ok(()),
        &mut |_| Ok(()),
    )
    .unwrap();
    let mut diagnostics = vec![];
    let state = crate::app_initialization::initialize_at(
        app.handle(),
        &mut diagnostics,
        opened,
        resources,
        git,
    )
    .unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    select_node(&state, &node);
    assert!(app.manage(state));
    cases(app.handle(), root, &node);
    print_record(
        "result",
        json!({"status":"passed","realHostCommands":true,"nativeWindowsCreated":0}),
    );
    drop(app);
}
