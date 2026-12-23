use super::*;
use crate::commands::orchestration::{control_orchestration, read_commands::get_orchestration};
use crate::commands::project_semantics_registry::project_registration::unregister_project;
use crate::control_plane::exit::ExitCoordinator;
use crate::startup_preparation::StartupPreparation;
use sdable_core::project_storage::{
    RemovalPhase,
    observation::{WriteObservation, install_write_observer},
};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

static WRITES: AtomicUsize = AtomicUsize::new(0);

fn observe_write(_: &WriteObservation) {
    WRITES.fetch_add(1, Ordering::Relaxed);
}

fn status(app: &tauri::AppHandle, project: &ProjectId) -> Value {
    let result = plan_material_exit::drive(
        app,
        get_orchestration(app.clone(), project.as_str().to_owned(), Some(true)),
    )
    .unwrap();
    serde_json::to_value(result).unwrap()
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, mode: &str) {
    assert!(matches!(mode, "never-played" | "paused" | "playing"));
    assert!(app.manage(StartupPreparation::default()));
    crate::control_plane::task_supervisor::install(app);
    let startup = app.state::<StartupPreparation>();
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new_inactive(&state, root);
    let project = &fixture.project.id;
    crate::startup_preparation::prepare_project(app.clone(), project.clone()).unwrap();
    plan_material_exit::drive(app, async {
        while startup.is_preparing() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    assert_eq!(
        startup.project(project).unwrap().unwrap().lifecycle_phase,
        "Active"
    );
    let initially = status(app, project);
    assert_eq!(initially["paused"], true);
    install_write_observer(observe_write);

    if mode != "never-played" {
        let before_play = WRITES.load(Ordering::Relaxed);
        let revision = initially["snapshot"]["configuration"]["revision"]
            .as_u64()
            .unwrap();
        plan_material_exit::drive(
            app,
            control_orchestration(
                app.clone(),
                project.as_str().to_owned(),
                "play".into(),
                revision,
                Some(sdable_core::orchestration::POLICY.into()),
                None,
                None,
                None,
                None,
            ),
        )
        .unwrap();
        work_round_start::settle(app);
        assert!(WRITES.load(Ordering::Relaxed) > before_play);
        let playing = status(app, project);
        assert_eq!(playing["paused"], false);
        let saved = playing["snapshot"]["configuration"].clone();
        if mode == "paused" {
            let before = WRITES.load(Ordering::Relaxed);
            plan_material_exit::drive(
                app,
                control_orchestration(
                    app.clone(),
                    project.as_str().to_owned(),
                    "pause".into(),
                    saved["revision"].as_u64().unwrap(),
                    None,
                    None,
                    None,
                    None,
                    None,
                ),
            )
            .unwrap();
            work_round_start::settle(app);
            let paused = status(app, project);
            assert_eq!(paused["paused"], true);
            assert_eq!(paused["snapshot"]["configuration"], saved);
            let writes = WRITES.load(Ordering::Relaxed) - before;
            assert_eq!(writes, 0);
            print_record(
                "orchestration_manual_pause",
                json!({"revision": saved["revision"], "projectWrites": writes}),
            );
        }
    }

    let before = status(app, project);
    assert_eq!(before["paused"], mode != "playing");
    if mode == "never-played" {
        assert!(before["snapshot"]["configuration"]["authorization"].is_null());
    }
    let removal = plan_material_exit::drive(
        app,
        unregister_project(app.clone(), project.as_str().to_owned()),
    )
    .unwrap();
    assert_eq!(&removal.id, project);
    let terminal =
        crate::startup_preparation::prepare_project(app.clone(), project.clone()).unwrap();
    assert_eq!(terminal.status, "removed");
    assert_eq!(terminal.lifecycle_phase, "Inactive");
    let receipt = state
        .project_removals
        .lock()
        .unwrap()
        .receipt(project, &terminal.request_id)
        .unwrap()
        .unwrap();
    assert_eq!(receipt.phase, RemovalPhase::Completed);
    assert!(
        !state
            .execution_registry
            .lock()
            .unwrap()
            .is_removing(project)
    );
    assert!(!state.sessions.project_store_registered(project));
    assert!(!fixture.database.exists());
    assert_eq!(
        git(&fixture.project.source_path, &["rev-parse", "HEAD"]),
        fixture.commit
    );

    let coordinator = app.state::<Arc<ExitCoordinator>>();
    let request = coordinator.review_exit().unwrap().0.unwrap().request_id;
    let exit = plan_material_exit::drive(
        app,
        crate::commands::app_exit::complete_app_exit(app, &request),
    )
    .unwrap();
    assert!(exit.failures.is_empty(), "{:?}", exit.diagnostics);
    assert!(exit.notices.is_empty(), "{:?}", exit.notices);
    assert_eq!(exit.stopped_project_count, 0);
    assert!(coordinator.take_exit_permission());
    print_record(
        "orchestration_closeout",
        json!({"mode":mode,"projectId":project,"receipt":receipt,"terminal":terminal,
            "sourceGitPreserved":true,"databaseRemoved":true,"removing":false,"exitPermitted":true}),
    );
}
