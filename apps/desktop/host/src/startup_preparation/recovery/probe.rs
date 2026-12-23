use super::*;
use crate::commands::{project_semantics_registry, projections_and_capture};
use crate::control_plane::task_supervisor;
use crate::git::Git;
use crate::isolated_host::{drive, run_isolated};
use fixture::{Fixture, database};
use rusqlite::Connection;
use sdable_core::project_storage::ProjectDataPaths;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

mod activation;
pub(crate) use activation::{ProbeRetry, run_activation_probe};
mod fixture;
pub(crate) use fixture::{healthy_project, register};
mod opens;

const CHANGED: &str = "Reconstruction repository or fixed Workspace identity changed";

fn record(kind: &str, value: Value) {
    println!("{}", json!({"observation":kind,"value":value}));
}

fn blocked(snapshot: &PreparationSnapshot, reason: &str) -> Value {
    assert_eq!(snapshot.status, "blocked", "{snapshot:?}");
    assert_eq!(snapshot.lifecycle_phase, "Preparing");
    let Some(CommandError::Failure(error)) = &snapshot.error else {
        panic!("expected original preparation failure {snapshot:?}")
    };
    let data = error.diagnostic_data();
    assert!(data.to_string().contains(reason), "{data}");
    data
}

fn denied_write(git: &Arc<Git>, fixture: &Fixture) -> Value {
    let basis = &fixture.basis;
    let session = git.maintenance_session();
    assert!(!basis.path.exists());
    let error = session
        .recover_workspace(&fixture.bad.source_path, basis)
        .unwrap_err();
    let data = APP_SCOPE.source(error).diagnostic_data();
    assert_eq!(data["scenario"], "gitOperationPending", "{data}");
    assert!(!basis.path.exists());
    data
}

fn wait_project(app: &tauri::AppHandle, project: &Project) -> PreparationSnapshot {
    let owner = app.state::<StartupPreparation>();
    drive(app, async {
        loop {
            let snapshot = owner.project(&project.id).unwrap().unwrap();
            if snapshot.status != "preparing" {
                return snapshot;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
}

pub(crate) fn check_health(app: &tauri::AppHandle, healthy: &Project) {
    prepare_project(app.clone(), healthy.id.clone()).unwrap();
    let ready = wait_project(app, healthy);
    assert_eq!(ready.lifecycle_phase, "Active", "{ready:?}");
    let principles = drive(
        app,
        project_semantics_registry::list_project_principles(
            app.clone(),
            healthy.id.as_str().to_owned(),
        ),
    )
    .unwrap();
    assert!(
        principles
            .iter()
            .any(|record| record.content == "Healthy project marker")
    );
    record(
        "healthyProjectRead",
        json!({"project":healthy.id, "phase":ready.lifecycle_phase, "principles":principles}),
    );
}

fn check_recovery(app: &tauri::AppHandle, fixture: &Fixture) {
    let state = app.state::<RegistryState>();
    let bad = &fixture.bad;
    let basis = &fixture.basis;
    let moved = bad.source_path.parent().unwrap().join("moved.git");
    fs::remove_file(bad.source_path.join(".git")).unwrap();
    fs::rename(moved, &basis.common_dir).unwrap();
    let pending = denied_write(&state.git, fixture);
    assert_eq!(
        pending["context"]["projectId"],
        bad.id.as_str(),
        "{pending}"
    );
    let before = opens::count(bad);
    retry_project_preparation(app.clone(), bad.id.clone()).unwrap();
    let retried = wait_project(app, bad);
    assert_eq!(retried.lifecycle_phase, "Active", "{retried:?}");
    let restricted = denied_write(&state.git, fixture);
    let wait = &restricted["context"]["gitWriteWait"];
    assert_eq!(wait["projectId"], bad.id.as_str(), "{restricted}");
    assert_eq!(wait["reason"], "receiptRecoveryRequired");
    assert_eq!(
        wait["recovery"]["recoverCommand"],
        "recover_change_execution"
    );
    record(
        "repositoryRecovery",
        json!({
            "project":bad.id, "opensBeforeRetry":before,"beforeRetry":pending,
            "afterRetry":restricted, "phase":retried.lifecycle_phase, "workspaceCreated":basis.path.exists()
        }),
    );
}

fn check_invalidation(app: &tauri::AppHandle, fixture: &Fixture) {
    let old = &fixture.old;
    let path = database(old);
    let saved = path.with_extension("original");
    fs::rename(&path, &saved).unwrap();
    fs::copy(&saved, &path).unwrap();
    let replacement = Connection::open(&path).unwrap();
    replacement
        .execute(
            "UPDATE project_storage_owner SET owner_project_id='different-owner' WHERE singleton=1",
            [],
        )
        .unwrap();
    drop(replacement);
    let observation = opens::Observation::start();
    let before = opens::count(old);
    prepare_project(app.clone(), old.id.clone()).unwrap();
    let failed = wait_project(app, old);
    let failure = blocked(&failed, "different-owner");
    let reopens = opens::count(old) - before;
    assert_eq!(reopens, 1);
    drop(observation);
    assert!(
        !app.state::<RegistryState>()
            .project_data
            .lock()
            .unwrap()
            .contains_key(&old.id)
    );
    fs::rename(&saved, &path).unwrap();
    assert_eq!(fs::read(path).unwrap(), fixture.old_bytes);
    record(
        "invalidatedProjectRecovery",
        json!({
            "project":old.id,"phase":failed.lifecycle_phase,"status":failed.status,
            "readOnlyReopens":reopens,"active":false,"failure":failure
        }),
    );
}

pub(crate) fn run_recovery_probe(root: &Path, critical: bool) {
    run_isolated(root, |app, application, resources, git, _| {
        let fixture = fixture::seed(root, &application, &git, critical);
        assert!(app.manage(git.clone()));
        assert!(app.manage(StartupPreparation::default()));
        task_supervisor::install(app);
        task_supervisor::supervisor(app).unwrap().stop_maintenance();
        let owner = app.state::<StartupPreparation>();
        let old = fixture.old.clone();
        let bad = fixture.bad.clone();
        let activation = Arc::new(Mutex::new(None));
        let measured = activation.clone();
        let observation = opens::Observation::start();
        let prepared_git = git.clone();
        StartupPreparation::launch_application_with(
            app.clone(),
            move |_| Ok(application),
            move |app, diagnostics, opened| {
                let preparing = [opens::count(&old), opens::count(&bad)];
                let state = app_initialization::initialize_at(
                    app,
                    diagnostics,
                    opened,
                    resources,
                    prepared_git.clone(),
                )?;
                assert!(Arc::ptr_eq(&state.git, &prepared_git));
                *measured.lock().unwrap() = Some(preparing);
                Ok(state)
            },
        )
        .unwrap();
        drive(app, async {
            while owner.application().unwrap().status == "preparing" {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        });
        let snapshot = owner.application().unwrap();
        let prepared = *activation.lock().unwrap();
        let total = [opens::count(&fixture.old), opens::count(&fixture.bad)];
        assert_eq!(fs::read(database(&fixture.old)).unwrap(), fixture.old_bytes);
        assert!(owner.project(&fixture.old.id).unwrap().is_none());
        let write = denied_write(&git, &fixture);
        assert_eq!(
            write["context"]["projectId"],
            fixture.bad.id.as_str(),
            "{write}"
        );
        if critical {
            let failure = blocked(&snapshot, CHANGED);
            assert_eq!(snapshot.phase, "Resume");
            assert!(prepared.is_none() && app.try_state::<RegistryState>().is_none());
            assert_eq!(total, [0, 1]);
            for (path, original) in &fixture.requests {
                assert_eq!(&fs::read(path).unwrap(), original);
            }
            record(
                "criticalRecovery",
                json!({
                    "project":fixture.bad.id,"phase":snapshot.lifecycle_phase,"step":snapshot.phase,
                    "status":snapshot.status,"business":false,"requestsRetained":fixture.requests.len(),
                    "failure":failure,"write":write,"historyReadOnlyOpens":total[1]
                }),
            );
            return;
        }
        assert_eq!(snapshot.lifecycle_phase, "Running", "{snapshot:?}");
        assert_eq!(prepared, Some([1, 1]));
        assert_eq!(total, [1, 1]);
        let state = app.state::<RegistryState>();
        assert!(state.project_data.lock().unwrap().is_empty());
        let projects = projections_and_capture::list_projects(app.state()).unwrap();
        assert_eq!(projects.len(), 3);
        for project in [&fixture.old, &fixture.bad, &fixture.healthy] {
            assert!(
                projects
                    .iter()
                    .any(|item| item.id == project.id && item.available)
            );
        }
        let diagnostics = projections_and_capture::get_startup_diagnostics(app.state());
        assert!(
            !diagnostics
                .iter()
                .any(|item| item.component == fixture.old.id.as_str())
        );
        let diagnostic = diagnostics
            .iter()
            .find(|item| item.component == fixture.bad.id.as_str())
            .expect("missing recovery diagnostic");
        assert!(
            diagnostic.data.to_string().contains(CHANGED),
            "{diagnostic:?}"
        );
        record(
            "registeredRecovery",
            json!({
                "phase":snapshot.lifecycle_phase,"projects":projects,"old":fixture.old.id,
                "layout":1,"unchanged":true,"activeProjects":state.project_data.lock().unwrap().len(),
                "oldReadOnlyOpens":{"preparing":prepared.unwrap()[0],"activating":total[0]-prepared.unwrap()[0]},
                "historyReadOnlyOpens":{"preparing":prepared.unwrap()[1],"activating":total[1]-prepared.unwrap()[1]},
                "diagnostic":diagnostic,"write":write
            }),
        );
        check_health(app, &fixture.healthy);
        check_recovery(app, &fixture);
        assert_eq!(opens::count(&fixture.old), 1);
        drop(observation);
        check_invalidation(app, &fixture);
    });
}
