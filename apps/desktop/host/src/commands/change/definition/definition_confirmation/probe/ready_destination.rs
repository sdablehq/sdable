use super::round_progress::{attach_continue, basis, bind_peer, prepare, prompt_log};
use super::work_round_start::{running_with_preparation, settle, wait_until};
use super::*;
use sdable_core::work_round::{WorkRoundOutcome, WorkflowControl};

pub(super) fn run(app: &tauri::AppHandle, root: &Path, node: &Path) {
    eprintln!("Ready destination probe: preparing controlled peer");
    prepare(app, root, node);
    let directory = root.join("ready-destination");
    fs::create_dir(&directory).unwrap();
    let state = app.state::<RegistryState>();
    let fixture = Fixture::new(&state, &directory);
    let change = running_with_preparation(&state, &fixture, "ready-destination", None, true);
    let project = &change.project_id;
    let id = &change.id;
    let attempt = change.attempt_id.as_ref().unwrap();
    let (worker, first_peer) = bind_peer(app, &fixture, &change, 0);
    let save_control = |playing| {
        state
            .change
            .authority
            .write_owned(project, |repo| {
                repo.save_workflow_control(
                    project,
                    &if playing {
                        WorkflowControl::playing(id.clone(), 10)
                    } else {
                        WorkflowControl::paused(id.clone(), "humanPaused", 10)
                    },
                )
            })
            .unwrap();
    };
    tauri::async_runtime::block_on(crate::commands::work_round::playback::play(
        app,
        project.clone(),
        id.clone(),
    ))
    .unwrap();
    wait_until(app, || {
        prompt_log(root)
            .iter()
            .any(|record| record["sessionId"] == first_peer)
    });
    save_control(false);
    attach_continue(app, &change, &worker, 0);
    fs::write(root.join("gates").join(&first_peer), b"end_turn\n").unwrap();
    assert!(state.sessions.wait_for_sessions_inactive(std::slice::from_ref(&worker.id), Duration::from_secs(15)).unwrap(), "bounded WorkRound observation timed out");
    eprintln!("Ready destination probe: settling the original worker");
    settle(app);
    let material = basis(app, &change);
    let (old, revision) = state
        .change
        .authority
        .read_owned(project, |repo| {
            let old = repo.latest_work_round(project, id, attempt)?.unwrap();
            Ok((old, repo.change(project, id)?.revision))
        })
        .unwrap();
    let db = rusqlite::Connection::open(&fixture.database).unwrap();
    db.execute(
        "UPDATE changes SET stage='Ready', candidate_basis=?1, revision=?2 WHERE id=?3",
        (&material, i64::try_from(revision + 1).unwrap(), id.as_str()),
    )
    .unwrap();
    let mut closed = old.clone();
    closed.outcome = Some(WorkRoundOutcome::Ready);
    closed.closed_at_ms = Some(closed.updated_at_ms);
    db.execute(
        "UPDATE work_rounds SET record_json=?1 WHERE id=?2",
        (serde_json::to_string(&closed).unwrap(), &closed.round_id),
    )
    .unwrap();
    let source = &fixture.project.source_path;
    git(
        source,
        &[
            "commit",
            "--allow-empty",
            "-m",
            "test: move Ready destination",
        ],
    );
    let observe = || {
        tauri::async_runtime::block_on(crate::commands::acceptance_preflight::preflight_accept(
            app.state::<RegistryState>(),
            project.as_str().into(),
            id.as_str().into(),
        ))
        .unwrap()
    };
    assert!(observe().basis_changes.is_some());
    eprintln!("Ready destination probe: checking paused observation");
    settle(app);
    assert_eq!(
        prompt_log(root).len(),
        1,
        "pause prevents automatic dispatch"
    );
    save_control(true);
    assert!(observe().basis_changes.is_some());
    tauri::async_runtime::block_on(crate::commands::work_round::reconcile_change(app, project, id))
        .unwrap();
    state.change.authority.read_owned(project, |repo| {
        let current = repo.change(project, id)?;
        assert_eq!(current.stage, Stage::Ready);
        assert_eq!(current.revision, revision + 1);
        assert_eq!(current.candidate_basis.as_deref(), Some(material.as_str()));
        assert_eq!(repo.latest_work_round(project, id, attempt)?.unwrap(), closed);
        Ok(())
    }).unwrap();
    assert_eq!(prompt_log(root).len(), 1);
    print_record("Ready 目标分支前进后等待人工决定", json!({"originalRound":old.round_id,"stage":"Ready"}));
}
