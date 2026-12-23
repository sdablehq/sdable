use super::*;
use crate::{
    application_storage,
    commands::{ReadyOperations, WorkRoundAdvances, session_message_queue::QueueDispatcher},
    control_plane::process,
};
use sdable_core::project_storage::ProjectRemovalStore;
use std::time::Instant;
use tauri::Listener;

const INVALID_RECEIPT: &str = "Removal receipt identity or phase is inconsistent";

pub(crate) struct ProbeRetry {
    application: PathBuf,
    resources: PathBuf,
}

impl ProbeRetry {
    pub(crate) fn launch(&self, app: tauri::AppHandle) -> Result<(), ErrorInput> {
        let application = self.application.clone();
        let resources = self.resources.clone();
        StartupPreparation::launch_application_with(
            app,
            move |_| Ok(application),
            move |app, diagnostics, opened| {
                let git = app.state::<Arc<Git>>().inner().clone();
                app_initialization::initialize_at(app, diagnostics, opened, resources, git)
            },
        )
    }
}

fn check_settled(app: &tauri::AppHandle) {
    let supervisor = task_supervisor::supervisor(app).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    assert!(drive(app, supervisor.wait_settled(deadline, true)).unwrap());
    assert!(app.state::<StartupPreparation>().close_report().settled());
    assert_eq!(process::active_process_count(), 0);
}

fn check_shell(app: &tauri::AppHandle) -> Value {
    let owner = app.state::<StartupPreparation>();
    let published = app.try_state::<RegistryState>().is_some();
    let ready = owner.application_ready();
    assert!(!published && !ready);
    assert!(
        owner
            .pending_application_activation
            .lock()
            .unwrap()
            .is_none()
    );
    let allowed = [
        "get_startup_preparation",
        "get_startup_diagnostics",
        "read_host_diagnostics",
        "inspect_storage_status",
        "retry_startup_preparation",
        "request_preparation_exit",
    ];
    let denied = ["list_projects", "prepare_project", "get_agent_catalog"];
    for command in allowed {
        assert!(startup::command_allowed(published && ready, command));
    }
    for command in denied {
        assert!(!startup::command_allowed(published && ready, command));
    }
    json!({"allowed":allowed,"denied":denied,"published":published,"ready":ready})
}

fn partial(
    app: &tauri::AppHandle,
    application: PathBuf,
    resources: PathBuf,
    git: Arc<Git>,
    fixture: &Fixture,
) {
    assert!(app.manage(ProbeRetry {
        application: application.clone(),
        resources: resources.clone(),
    }));
    let phases = Arc::new(Mutex::new(vec![
        get_startup_preparation(app.state())
            .unwrap()
            .lifecycle_phase
            .to_owned(),
    ]));
    let observed = phases.clone();
    app.listen(EVENT, move |event| {
        let snapshot: Value = serde_json::from_str(event.payload()).unwrap();
        let phase = snapshot["lifecyclePhase"].as_str().unwrap();
        let mut observed = observed.lock().unwrap();
        if observed.last().unwrap() != phase {
            observed.push(phase.to_owned());
        }
    });
    let healthy = fixture.healthy.clone();
    let root = application.clone();
    let prepared_git = git.clone();
    let original = Arc::new(Mutex::new(None));
    let captured = original.clone();
    assert!(app.try_state::<QueueDispatcher>().is_none());
    assert!(app.try_state::<ReadyOperations>().is_none());
    assert!(app.try_state::<WorkRoundAdvances>().is_none());
    StartupPreparation::launch_application_with(
        app.clone(),
        move |_| Ok(root),
        move |app, diagnostics, opened| {
            assert_eq!(get_startup_preparation(app.state()).unwrap().lifecycle_phase, "Activating");
            assert!(application_storage::acquire(&opened.root).is_err());
            ProjectRemovalStore::open(&opened.database)
                .unwrap()
                .begin(&healthy, "original-request")
                .unwrap();
            let changed = Connection::open(&opened.database)
                .unwrap()
                .execute(
                    "UPDATE project_removal_requests SET request_id='different-request' WHERE request_id='original-request'",
                    [],
                )
                .unwrap();
            assert_eq!(changed, 1);
            let result = app_initialization::initialize_at(app, diagnostics, opened, resources, prepared_git);
            if let Err(error) = &result {
                *captured.lock().unwrap() = Some(error.diagnostic_data());
            }
            result
        },
    )
    .unwrap();
    check_settled(app);
    let snapshot = get_startup_preparation(app.state()).unwrap();
    assert_eq!(snapshot.status, "blocked", "{snapshot:?}");
    assert_eq!(snapshot.lifecycle_phase, "Activating");
    assert_eq!(
        phases.lock().unwrap().as_slice(),
        ["Bootstrapping", "Preparing", "Activating"]
    );
    assert!(app.try_state::<QueueDispatcher>().is_some());
    assert!(app.try_state::<ReadyOperations>().is_some());
    assert!(app.try_state::<WorkRoundAdvances>().is_some());
    assert!(
        !task_supervisor::supervisor(app)
            .unwrap()
            .maintenance_stopping()
    );
    let shell = check_shell(app);
    let Some(CommandError::Failure(error)) = &snapshot.error else {
        panic!("missing activation error {snapshot:?}");
    };
    let original = original.lock().unwrap().take().unwrap();
    assert!(original.to_string().contains(INVALID_RECEIPT), "{original}");
    assert_eq!(original["errorId"], error.error_id().unwrap());
    let diagnostics = projections_and_capture::get_startup_diagnostics(app.state());
    let activation = diagnostics.iter().find(|d| d.component == "host").unwrap();
    assert_eq!(activation.data["errorId"], original["errorId"]);
    assert!(activation.data.to_string().contains(INVALID_RECEIPT));
    let prior = diagnostics
        .iter()
        .find(|d| d.component == fixture.bad.id.as_str())
        .unwrap();
    assert!(prior.data.to_string().contains(CHANGED));
    let log = projections_and_capture::read_host_diagnostics(None).unwrap();
    assert!(log.content.contains(error.error_id().unwrap()));
    let write = denied_write(&git, fixture);
    assert_eq!(write["context"]["projectId"], fixture.bad.id.as_str());
    drop(application_storage::acquire(&application).unwrap());
    drop(ProjectRemovalStore::open(&application_storage::database_path(&application)).unwrap());
    record(
        "partialActivation",
        json!({
            "phases":*phases.lock().unwrap(),"status":snapshot.status,"requestId":snapshot.request_id,
            "registered":["QueueDispatcher","ReadyOperations","WorkRoundAdvances"],
            "reacquired":["application","removals"],"maintenanceDisabled":false,
            "tasksSettled":true,"processes":process::active_process_count(),"shell":shell,
            "activation":activation,"retained":prior,"write":write
        }),
    );
    let retry = retry_startup_preparation(app.clone()).unwrap();
    assert_ne!(retry.request_id, snapshot.request_id);
    check_settled(app);
    let retried = get_startup_preparation(app.state()).unwrap();
    assert_eq!(retried.request_id, retry.request_id);
    let failure = blocked(&retried, INVALID_RECEIPT);
    if let Some(path) = std::env::var_os("SDABLE_TEST_BLOCKED_LAYER") {
        std::fs::write(
            path,
            serde_json::to_vec(&json!({"blocked":snapshot, "retried":retried})).unwrap(),
        )
        .unwrap();
    }
    let shell = check_shell(app);
    let write = denied_write(&git, fixture);
    assert_eq!(write["context"]["projectId"], fixture.bad.id.as_str());
    drop(application_storage::acquire(&application).unwrap());
    record(
        "activationRetry",
        json!({
            "phase":retried.lifecycle_phase,"requestId":retried.request_id,"status":retried.status,
            "shell":shell,"failure":failure,"write":write,"tasksSettled":true
        }),
    );
    request_preparation_exit(app.clone()).unwrap();
    check_settled(app);
    record(
        "activationExit",
        json!({"requested":true,"tasksSettled":true,"processes":process::active_process_count()}),
    );
}

fn receipt_block(git: &Arc<Git>, fixture: &Fixture) -> Value {
    let write = denied_write(git, fixture);
    let wait = &write["context"]["gitWriteWait"];
    assert_eq!(wait["projectId"], fixture.bad.id.as_str(), "{write}");
    assert_eq!(wait["reason"], "receiptRecoveryRequired", "{write}");
    write
}

fn invalidate(
    app: &tauri::AppHandle,
    application: PathBuf,
    resources: PathBuf,
    git: Arc<Git>,
    fixture: Fixture,
) {
    let project = &fixture.bad;
    let moved = project.source_path.parent().unwrap().join("moved.git");
    fs::remove_file(project.source_path.join(".git")).unwrap();
    fs::rename(moved, &fixture.basis.common_dir).unwrap();
    let path = database(project);
    let replacement = path.with_extension("replacement");
    fs::write(&replacement, &fixture.old_bytes).unwrap();
    let fixture = Arc::new(fixture);
    let prepared = fixture.clone();
    let prepared_git = git.clone();
    task_supervisor::supervisor(app).unwrap().stop_maintenance();
    let _observation = opens::Observation::start();
    StartupPreparation::launch_application_with(
        app.clone(),
        move |_| Ok(application),
        move |app, diagnostics, opened| {
            let snapshot = get_startup_preparation(app.state()).unwrap();
            assert_eq!(snapshot.lifecycle_phase, "Activating");
            assert!(app.try_state::<RegistryState>().is_none());
            let project = &prepared.bad;
            assert!(
                !diagnostics
                    .iter()
                    .any(|item| item.component == project.id.as_str())
            );
            let reads = opens::count(project);
            assert_eq!(reads, 1);
            let before = receipt_block(&prepared_git, &prepared);
            for suffix in ["", "-wal", "-shm", "-journal"] {
                let source = path.with_extension(format!("sqlite3{suffix}"));
                if suffix.is_empty() || source.try_exists().unwrap() {
                    fs::rename(source, path.with_extension(format!("original{suffix}"))).unwrap();
                }
            }
            fs::rename(replacement, &path).unwrap();
            let restricted = receipt_block(&prepared_git, &prepared);
            record(
                "beforeOwnerActivation",
                json!({
                    "phase":snapshot.lifecycle_phase,"project":project.id,"readOnlyOpens":reads,
                    "before":before,"afterReplacement":restricted,"replacementOwner":prepared.old.id
                }),
            );
            let state = app_initialization::initialize_at(
                app,
                diagnostics,
                opened,
                resources,
                prepared_git.clone(),
            )?;
            assert!(Arc::ptr_eq(&state.git, &prepared_git));
            assert_eq!(opens::count(project), reads);
            Ok(state)
        },
    )
    .unwrap();
    check_settled(app);
    let snapshot = get_startup_preparation(app.state()).unwrap();
    assert_eq!(snapshot.lifecycle_phase, "Running", "{snapshot:?}");
    if let Some(path) = std::env::var_os("SDABLE_TEST_RUNNING_LAYER") {
        std::fs::write(path, serde_json::to_vec(&snapshot).unwrap()).unwrap();
    }
    let project = &fixture.bad;
    let state = app.state::<RegistryState>();
    assert!(state.project_data.lock().unwrap().is_empty());
    let at_ready = opens::count(project);
    assert_eq!(at_ready, 1);
    let restricted = receipt_block(&state.git, &fixture);
    prepare_project(app.clone(), project.id.clone()).unwrap();
    let failed = wait_project(app, project);
    let failure = blocked(&failed, fixture.old.id.as_str());
    let reopens = opens::count(project) - at_ready;
    assert_eq!(reopens, 1);
    assert!(!state.project_data.lock().unwrap().contains_key(&project.id));
    assert_eq!(fs::read(database(project)).unwrap(), fixture.old_bytes);
    let write = denied_write(&state.git, &fixture);
    assert_eq!(
        write["context"]["projectId"],
        project.id.as_str(),
        "{write}"
    );
    check_settled(app);
    record(
        "activationSourceRecheck",
        json!({
            "application":snapshot.lifecycle_phase,"atReady":restricted,"project":project.id,
            "phase":failed.lifecycle_phase,"status":failed.status,"readOnlyReopens":reopens,
            "failure":failure,"active":false,"write":write,"workspaceCreated":fixture.basis.path.exists()
        }),
    );
}

pub(crate) fn run_activation_probe(root: &Path, invalidated: bool) {
    run_isolated(root, |app, application, resources, git, _| {
        let fixture = fixture::seed(root, &application, &git, false);
        assert!(app.manage(git.clone()));
        assert!(app.manage(StartupPreparation::default()));
        task_supervisor::install(app);
        if invalidated {
            invalidate(app, application, resources, git, fixture);
        } else {
            partial(app, application, resources, git, &fixture);
        }
    });
}
