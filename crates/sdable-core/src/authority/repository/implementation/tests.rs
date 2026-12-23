#![cfg(test)]
use super::super::tests::{p, ready_with_basis, repo, run};
use crate::{
    authority::{CommandId, Stage, review},
    authority_storage::AuthorityRepository,
    session::SessionStore,
};

fn c(value: &str) -> CommandId {
    CommandId::from(value.to_owned())
}

#[test]
fn rework_input_survives_until_first_managed_worker_admission() {
    use crate::session::{SessionAnchorKind, SessionMessageSource, TurnId};

    let (dir, mut repo, draft) = repo();
    let running = run(&mut repo, &draft);
    assert_eq!(
        repo.pending_rework_worker_review(&p(), &draft.id).unwrap(),
        None
    );
    let (ready, _) = ready_with_basis(&mut repo, &running);
    let review = repo
        .save_review_draft(
            &p(),
            &draft.id,
            "candidate",
            ready.review_revision,
            review::ReviewComments {
                observations: Vec::new(),
                overall: "Keep the cancellation case".into(),
                ..Default::default()
            },
            c("save-review"),
        )
        .unwrap();
    let reworked = repo
        .commit_rework(&p(), &draft.id, c("original:rework"), ready.revision)
        .unwrap();
    let path = dir.path().join("authority.sqlite3");
    drop(repo);
    let mut repo = AuthorityRepository::open_project(&path, &p()).unwrap();
    assert_eq!(
        repo.pending_rework_worker_review(&p(), &draft.id).unwrap(),
        Some(review.clone())
    );

    let before = SessionStore::default();
    let mut sessions = before.clone();
    let worker = sessions
        .open_change_session(
            &p(),
            draft.id.clone(),
            vec![],
            Stage::Running,
            reworked.attempt_id.clone(),
            "codex".into(),
            "later-play:open-session".into(),
        )
        .unwrap();
    let at = reworked.stage_entered_at_ms.unwrap() + 1;
    sessions
        .persist_project_delta(&path, &p(), &before)
        .unwrap();
    repo.bind_work_round(
        &p(),
        &draft.id,
        reworked.attempt_id.as_ref().unwrap(),
        &worker.id,
        at,
    )
    .unwrap();
    assert_eq!(
        repo.pending_rework_worker_review(&p(), &draft.id).unwrap(),
        Some(review)
    );

    let before = sessions.clone();
    let turn = TurnId::from("turn:later-play:session-turn".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &worker.id,
            "model".into(),
            None,
            None,
            None,
            "input-fingerprint".into(),
            "assistant:later-play".into(),
            at,
        )
        .unwrap();
    sessions
        .admit_human_anchor(
            &worker.id,
            &turn,
            "user:turn:later-play:session-turn",
            SessionAnchorKind::HumanCommand,
            SessionMessageSource::Sdable,
            "Rework",
        )
        .unwrap();
    sessions
        .persist_project_delta(&path, &p(), &before)
        .unwrap();
    assert_eq!(
        repo.pending_rework_worker_review(&p(), &draft.id).unwrap(),
        None
    );
}
