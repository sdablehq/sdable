#![cfg(test)]
use super::*;
use sdable_core::authority::{AttemptId, Stage};
use sdable_core::evidence::review::ReviewResultStatus;
use sdable_core::session::{AgentTurnStatus, SessionStatus};

fn build(
    project: &ProjectId,
    sessions: &SessionStore,
    reviews: Vec<ReviewSessionSummary>,
) -> Vec<DesktopSessionProjection> {
    super::build_navigation(
        project,
        sessions,
        sessions.sessions_for_project(project),
        reviews,
    )
    .unwrap()
}

fn project() -> ProjectId {
    ProjectId::from("review-navigation".to_owned())
}
fn session(store: &mut SessionStore, key: &str, reviewer: bool) -> AgentSession {
    let session = store
        .open_change_session(
            &project(),
            "change".to_owned().into(),
            vec![],
            if reviewer {
                Stage::Running
            } else {
                Stage::Draft
            },
            reviewer.then(|| AttemptId::from("attempt".to_owned())),
            "codex".into(),
            format!("open:{key}"),
        )
        .unwrap();
    if reviewer {
        store
            .bind_intent(&session.id, AgentTrigger::EvidenceReview)
            .unwrap()
    } else {
        let turn = crate::commands::definition_recovery::test_support::human_turn(
            store,
            &session.id,
            &format!("turn:{key}"),
            sdable_core::session::SessionAnchorKind::UserMessage,
        );
        store
            .finish_turn(&turn.id, AgentTurnStatus::Completed, None, None, 20)
            .unwrap();
        store.session(&session.id).unwrap()
    }
}
fn summary(
    reviewer: &AgentSession,
    requester: Option<&AgentSession>,
    time: u64,
    status: ReviewResultStatus,
) -> ReviewSessionSummary {
    ReviewSessionSummary {
        session_id: reviewer.id.clone(),
        change_id: "change".to_owned().into(),
        attempt_id: "attempt".to_owned().into(),
        ready_request_id: requester.map(|_| format!("request:{time}")),
        requester_session_id: requester.map(|worker| worker.id.clone()),
        request_created_at_ms: requester.map(|_| time),
        status,
        policy_digest: sdable_core::evidence::review::policy_digest(),
        material_basis: "basis".into(),
        codebase_approved: match status {
            ReviewResultStatus::Approved => Some(true),
            ReviewResultStatus::ChangesRequested => Some(false),
            _ => None,
        },
    }
}
fn review<'a>(
    rows: &'a [DesktopSessionProjection],
    id: &SessionId,
) -> &'a EvidenceReviewProjection {
    rows.iter()
        .find(|row| &row.runtime.session.id == id)
        .unwrap()
        .evidence_review
        .as_ref()
        .unwrap()
}

#[test]
fn workers_get_views_without_material_and_reviewers_do_not() {
    use crate::agent_runtime::capabilities::SessionViewId;

    let mut sessions = SessionStore::default();
    let worker = session(&mut sessions, "view-worker", false);
    let reviewer = session(&mut sessions, "view-reviewer", true);
    let reviews = vec![summary(
        &reviewer,
        Some(&worker),
        1,
        ReviewResultStatus::Approved,
    )];
    let rows = build(&project(), &sessions, reviews);
    let worker_row = rows
        .iter()
        .find(|row| row.runtime.session.id == worker.id)
        .unwrap();
    assert!(
        worker_row
            .session_views
            .contains(&SessionViewId::DefinitionPlan)
    );
    assert!(
        worker_row
            .session_views
            .contains(&SessionViewId::Subsessions)
    );
    assert_eq!(
        review(&rows, &reviewer.id).requester_session_id,
        Some(worker.id.clone())
    );
    let reviewer_row = rows
        .iter()
        .find(|row| row.runtime.session.id == reviewer.id)
        .unwrap();
    assert!(reviewer_row.session_views.is_empty());
}

#[test]
fn definition_view_is_independent_of_revision_material() {
    use crate::agent_runtime::capabilities::SessionViewId;
    use sdable_core::session::InteractionKind;

    let mut sessions = SessionStore::default();
    let worker = session(&mut sessions, "historical-view", false);
    let sibling = session(&mut sessions, "same-change-no-revision", false);
    sessions
        .submit_interaction(
            "registered",
            &worker.id,
            None,
            InteractionKind::DefinitionRevision,
            serde_json::json!({"kind":"definitionRevision","arguments":{
                "proposalRevision":5,"proposalFingerprint":"exact","submissionFingerprint":"source"
            }}),
            false,
        )
        .unwrap();
    let rows = build(&project(), &sessions, vec![]);
    let views = |id| {
        &rows
            .iter()
            .find(|row| row.session_id() == id)
            .unwrap()
            .session_views
    };
    assert!(views(&worker.id).contains(&SessionViewId::DefinitionPlan));
    assert!(views(&sibling.id).contains(&SessionViewId::DefinitionPlan));
}

#[test]
fn repeated_projection_keeps_multiple_workers_rounds_and_authoritative_outcomes() {
    let mut sessions = SessionStore::default();
    let a = session(&mut sessions, "worker-a", false);
    let b = session(&mut sessions, "worker-b", false);
    let a1 = session(&mut sessions, "a1", true);
    let b1 = session(&mut sessions, "b1", true);
    let a2 = session(&mut sessions, "a2", true);
    let summaries = vec![
        summary(&a2, Some(&a), 30, ReviewResultStatus::Approved),
        summary(&b1, Some(&b), 20, ReviewResultStatus::Failed),
        summary(&a1, Some(&a), 10, ReviewResultStatus::ChangesRequested),
    ];
    let rows = build(&project(), &sessions, summaries.clone());
    assert_eq!(rows.len(), 5);
    assert_eq!(
        review(&rows, &a1.id).requester_session_id,
        Some(a.id.clone())
    );
    assert_eq!(review(&rows, &a1.id).order, Some(1));
    assert_eq!(review(&rows, &a2.id).order, Some(2));
    assert_eq!(
        review(&rows, &a1.id).ready_request_id.as_deref(),
        Some("request:10")
    );
    assert_eq!(
        review(&rows, &a2.id).ready_request_id.as_deref(),
        Some("request:30")
    );
    assert_eq!(
        review(&rows, &b1.id).requester_session_id,
        Some(b.id.clone())
    );
    assert_eq!(review(&rows, &b1.id).order, Some(1));
    assert_eq!(review(&rows, &a1.id).status, "changesRequested");
    assert_eq!(review(&rows, &a2.id).status, "approved");
    assert_eq!(review(&rows, &b1.id).status, "failed");
    let projection = serde_json::to_value(&rows).unwrap();
    let projected_a1 = projection
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["session"]["id"] == a1.id.as_str())
        .unwrap();
    assert_eq!(
        projected_a1["evidenceReview"]["readyRequestId"],
        "request:10"
    );
    assert!(a.attempt_id.is_none());
    let mut reversed = summaries;
    reversed.reverse();
    assert_eq!(
        serde_json::to_value(&rows).unwrap(),
        serde_json::to_value(build(&project(), &sessions, reversed)).unwrap()
    );
    assert!(sessions.children_of(&a.id).is_empty());
    assert!(sessions.child_for_parent(&a.id, &a1.id).is_err());
    assert!(sessions.child_for_parent(&b.id, &b1.id).is_err());
    assert_eq!(sessions.session(&a.id).unwrap().revision, a.revision);
    assert_eq!(sessions.session(&a1.id).unwrap().revision, a1.revision);
}

#[test]
fn pending_and_unknown_reviews_remain_visible_without_exposing_connection_scaffolding() {
    let mut sessions = SessionStore::default();
    let worker = session(&mut sessions, "worker", false);
    let pending = session(&mut sessions, "pending", true);
    let legacy = session(&mut sessions, "unknown", true);
    let orphan = session(&mut sessions, "old-orphan", true);
    let scaffold = sessions
        .open_change_session(
            &project(),
            "change".to_owned().into(),
            vec![],
            Stage::Running,
            Some("attempt".to_owned().into()),
            "codex".into(),
            "scaffold".into(),
        )
        .unwrap();
    let rows = build(
        &project(),
        &sessions,
        vec![
            summary(&pending, Some(&worker), 1, ReviewResultStatus::Pending),
            summary(&legacy, None, 0, ReviewResultStatus::Failed),
        ],
    );
    assert_eq!(rows.len(), 4);
    assert!(!rows.iter().any(|row| row.runtime.session.id == scaffold.id));
    let pending_row = rows
        .iter()
        .find(|row| row.runtime.session.id == pending.id)
        .unwrap();
    assert!(!pending_row.runtime.active_turn);
    assert_eq!(review(&rows, &pending.id).status, "incomplete");
    assert!(review(&rows, &legacy.id).requester_session_id.is_none());
    assert!(review(&rows, &legacy.id).ready_request_id.is_none());
    assert!(review(&rows, &legacy.id).order.is_none());
    assert!(
        rows.iter()
            .find(|row| row.runtime.session.id == orphan.id)
            .unwrap()
            .evidence_review
            .is_none()
    );
    assert!(sessions.turns_for_session(&pending.id).is_empty());
}

#[test]
fn absent_or_foreign_requesters_do_not_guess_and_archival_does_not_reassign_history() {
    let mut sessions = SessionStore::default();
    let worker = session(&mut sessions, "worker", false);
    let reviewer = session(&mut sessions, "review", true);
    let foreign = sessions
        .open_change_session(
            &project(),
            "different-change".to_owned().into(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "foreign".into(),
        )
        .unwrap();
    let foreign_rows = build(
        &project(),
        &sessions,
        vec![summary(
            &reviewer,
            Some(&foreign),
            1,
            ReviewResultStatus::Pending,
        )],
    );
    assert!(
        review(&foreign_rows, &reviewer.id)
            .requester_session_id
            .is_none()
    );
    let mut missing = summary(&reviewer, Some(&worker), 2, ReviewResultStatus::Pending);
    missing.requester_session_id = Some("missing".to_owned().into());
    assert!(
        review(&build(&project(), &sessions, vec![missing]), &reviewer.id)
            .order
            .is_none()
    );
    let source = summary(&reviewer, Some(&worker), 3, ReviewResultStatus::Pending);
    let current = sessions.session(&worker.id).unwrap();
    sessions
        .archive_session(&worker.id, "archive-worker".into(), current.revision)
        .unwrap();
    let rows = build(&project(), &sessions, vec![source]);
    assert_eq!(
        review(&rows, &reviewer.id).requester_session_id,
        Some(worker.id.clone())
    );
    assert_eq!(
        sessions.session(&reviewer.id).unwrap().status,
        reviewer.status
    );
    assert_eq!(
        sessions.session(&worker.id).unwrap().status,
        SessionStatus::Archived
    );
}

#[test]
fn bounded_family_summary_includes_child_and_omits_unselected_history() {
    let mut sessions = SessionStore::default();
    let root = session(&mut sessions, "bounded-root", false);
    let historical = session(&mut sessions, "outside-summary", false);
    let turn = sdable_core::session::TurnId::from("turn:child-parent".to_owned());
    sessions
        .begin_turn(
            turn.clone(),
            &root.id,
            "model".into(),
            None,
            None,
            None,
            "input:child".into(),
            "event:child".into(),
            1,
        )
        .unwrap();
    sessions.mark_turn_running(&turn).unwrap();
    let child = sessions
        .admit_delegated_session(
            &root.id,
            &turn,
            "delegate:bounded",
            "read bounded facts",
            "agent",
            "model",
            None,
            None,
        )
        .unwrap()
        .session;
    use crate::agent_runtime::capabilities::{SessionViewId, resolve_views};

    let mut selected = sessions.family_sessions(&root.id);
    let parent = selected.iter_mut().find(|s| s.id == root.id).unwrap();
    parent.adapter = "opencode".into();
    assert!(
        !resolve_views(parent)
            .unwrap()
            .contains(&SessionViewId::Subsessions)
    );
    let rows = super::build_navigation(&project(), &sessions, selected, vec![]).unwrap();
    let parent = rows
        .iter()
        .find(|row| row.runtime.session.id == root.id)
        .unwrap();
    assert!(parent.session_views.contains(&SessionViewId::Subsessions));
    assert!(rows.iter().any(|row| row.runtime.session.id == child.id));
    assert!(
        rows.iter()
            .all(|row| row.runtime.session.id != historical.id)
    );
}

#[test]
fn navigation_selects_rail_identities_and_caps_globals() {
    let mut sessions = SessionStore::default();
    let rail = session(&mut sessions, "selected-rail", false);
    let history = session(&mut sessions, "unselected-history", false);
    let mut serialized = serde_json::to_value(&sessions).unwrap();
    serialized["sessions"][history.id.as_str()]["subject"]["changeId"] =
        serde_json::json!("terminal-history");
    let mut sessions: SessionStore = serde_json::from_value(serialized).unwrap();
    for i in 0..70 {
        let global = sessions
            .open_global_session(
                &project(),
                sdable_core::session::SessionSpace::Changes,
                "codex".into(),
                format!("global:{i}"),
            )
            .unwrap();
        let turn = crate::commands::definition_recovery::test_support::human_turn(
            &mut sessions,
            &global.id,
            &format!("global-turn:{i}"),
            sdable_core::session::SessionAnchorKind::UserMessage,
        );
        sessions
            .finish_turn(&turn.id, AgentTurnStatus::Completed, None, None, 20)
            .unwrap();
    }
    let selected = sessions.navigation_sessions(
        &project(),
        &[rail.change_id().unwrap().clone()].into_iter().collect(),
        50,
    );
    assert_eq!(
        selected.iter().filter(|s| s.change_id().is_none()).count(),
        50
    );
    assert!(selected.iter().all(|s| s.id != history.id));
    let rows = super::build_navigation(&project(), &sessions, selected, vec![]).unwrap();
    assert_eq!(rows.len(), 51);
}

#[test]
fn work_round_history_projects_closed_worker_as_intercepted_history() {
    let dir = tempfile::tempdir().unwrap();
    let project = project();
    let mut authority = sdable_core::authority_storage::AuthorityRepository::create_project(
        &dir.path().join("authority.sqlite3"),
        &project,
    )
    .unwrap();
    let mut sessions = SessionStore::default();
    let change = authority
        .create_change(
            &project,
            sdable_core::authority::CommandId::from("create:history".to_owned()),
            sdable_core::authority::CreateChangeInput {
                title: "History".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
    let worker = sessions
        .open_change_session(
            &project,
            change.clone(),
            vec![],
            Stage::Draft,
            None,
            "codex".into(),
            "open:history".to_owned(),
        )
        .unwrap();
    let attempt = AttemptId::from("attempt:history".to_owned());
    let round = authority
        .ensure_work_round(&project, &change, &attempt, &worker.id, 1)
        .unwrap();
    let current = work_round_membership(&authority, &project, &worker)
        .unwrap()
        .expect("open round binds the worker");
    assert!(!current.historical);
    assert!(!current.commands_intercepted);

    authority
        .close_work_round(
            &project,
            &change,
            &round.round_id,
            sdable_core::work_round::WorkRoundOutcome::Stopped,
            2,
        )
        .unwrap();
    let history = work_round_membership(&authority, &project, &worker)
        .unwrap()
        .expect("a closed round makes its worker history");
    assert!(history.historical);
    assert!(history.commands_intercepted);
}
