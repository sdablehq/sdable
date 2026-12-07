use super::*;
use crate::{
    control_plane::{exit::ExitCoordinator, task_supervisor::supervisor},
    startup_preparation::StartupPreparation,
};
use sdable_core::session::DefinitionPlanRepository;
use std::{future::Future, time::Duration};

pub(super) fn drive<F: Future>(app: &tauri::AppHandle, future: F) -> F::Output {
    let owner = supervisor(app).unwrap();
    tauri::async_runtime::block_on(async {
        tokio::pin!(future);
        tokio::time::timeout(Duration::from_secs(50), async {
            loop {
                owner.poll();
                tokio::select! {
                    result = &mut future => break result,
                    _ = tokio::time::sleep(Duration::from_millis(10)) => {},
                }
            }
        })
        .await
        .expect("Host exit probe exceeded its deadline")
    })
}

pub(super) fn run(app: &tauri::AppHandle, root: &Path, retry: bool) {
    use crate::commands::definition_materials::temporary::{
        MaterialContext, with_material_outcome,
    };

    assert!(app.manage(StartupPreparation::default()));
    crate::control_plane::task_supervisor::install(app);
    let startup = app.state::<StartupPreparation>();
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new_inactive(&state, root);
    let project = &fixture.project.id;
    crate::startup_preparation::prepare_project(app.clone(), project.clone()).unwrap();
    drive(app, async {
        while startup.is_preparing() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    let opened = startup.project(project).unwrap().unwrap();
    assert_eq!(opened.lifecycle_phase, "Active", "{opened:?}");
    let lifecycle = opened.project_lifecycle.unwrap();

    let repo = DefinitionPlanRepository::open(&fixture.database, project).unwrap();
    let owner = "plan-material-exit";
    let context = MaterialContext {
        on_started: None,
        project_id: project,
        change_id: None,
        database_path: &fixture.database,
        owner,
        request_id: "request",
    };
    let mut obstruction = PathBuf::new();
    let seeded = state
        .git
        .execute_sync(|git| {
            Ok::<_, sdable_core::error::ErrorInput>(with_material_outcome(
                git,
                &fixture.project.source_path,
                &context,
                &fixture.commit,
                "HEAD",
                |_, worktree, _| {
                    obstruction = worktree.parent().unwrap().join("io/unknown");
                    fs::write(&obstruction, "preserve until retry").unwrap();
                    Ok(())
                },
            ))
        })
        .unwrap();
    seeded.operation.unwrap();
    assert!(seeded.cleanup.is_err());
    let generation = repo.material_generation(owner).unwrap().unwrap();
    if !retry {
        fs::remove_file(&obstruction).unwrap();
    }

    let coordinator = app.state::<Arc<ExitCoordinator>>();
    let request = coordinator.review_exit().unwrap().0.unwrap().request_id;
    let first = drive(
        app,
        crate::commands::app_exit::complete_app_exit(app, &request),
    )
    .unwrap();
    let finished = if retry {
        assert_eq!(first.stopped_project_count, 0);
        assert!(
            serde_json::to_string(&first.diagnostics)
                .unwrap()
                .contains("Definition captures contain unknown material"),
            "{:?}",
            first.diagnostics
        );
        assert!(!coordinator.take_exit_permission());
        let failed = startup.project(project).unwrap().unwrap();
        assert_eq!(failed.lifecycle_phase, "Quiescing");
        assert_eq!(failed.status, "blocked");
        assert!(Arc::ptr_eq(&lifecycle, &failed.project_lifecycle.unwrap()));
        assert!(state.sessions.lock(project).is_err());
        assert_eq!(
            repo.material_generation(owner).unwrap().unwrap().generation,
            generation.generation
        );
        assert_eq!(coordinator.request().unwrap().unwrap().request_id, request);
        fs::remove_file(&obstruction).unwrap();
        drive(
            app,
            crate::commands::app_exit::resolve_app_exit(app.clone(), request.clone(), true),
        )
        .unwrap()
        .unwrap()
    } else {
        first
    };
    assert!(finished.failures.is_empty(), "{:?}", finished.diagnostics);
    assert!(finished.notices.is_empty(), "{:?}", finished.notices);
    assert_eq!(finished.stopped_project_count, 1);
    assert!(coordinator.take_exit_permission());
    let closed = startup.project(project).unwrap().unwrap();
    assert_eq!(closed.lifecycle_phase, "Inactive");
    assert!(Arc::ptr_eq(&lifecycle, &closed.project_lifecycle.unwrap()));
    assert!(!state.sessions.project_store_registered(project));
    assert!(!obstruction.parent().unwrap().parent().unwrap().exists());
    let database =
        sdable_core::project_storage::ProjectDatabase::open_read(&fixture.database, project)
            .unwrap();
    let material_retained: bool = database
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM definition_material_generations WHERE owner = ?1)",
            [owner],
            |row| row.get(0),
        )
        .unwrap();
    assert!(!material_retained);
    print_record(
        "plan_material_exit",
        json!({"retry": retry, "projectInactive": true, "materialRemoved": true}),
    );
}
