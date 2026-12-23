#![cfg(test)]
use super::*;
use crate::{
    authority::{ChangeId, ChangeListQuery, CommandId, CreateChangeInput},
    session::SessionSummarySource,
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
};

struct Source<'a> {
    fixture: &'a Fixture,
    by_change: &'a BTreeMap<ChangeId, SessionId>,
    loaded: RefCell<Vec<Vec<ChangeId>>>,
}
impl SessionSummarySource for Source<'_> {
    fn has_established_change_session(
        &self,
        project: &ProjectId,
        change: &ChangeId,
    ) -> Result<bool, crate::error::ErrorInput> {
        self.fixture
            .read(SessionReadScope::ChangeSummaries(vec![change.clone()]))
            .has_established_change_session(project, change)
    }

    fn read_change_activity(
        &self,
        project: &ProjectId,
        ids: &[ChangeId],
        scope: crate::session::ChangeSessionRead,
    ) -> Result<crate::session::ChangeSessionFacts, crate::error::ErrorInput> {
        let selected = self
            .fixture
            .read(SessionReadScope::ChangeSummaries(ids.to_vec()));
        let expected: BTreeSet<_> = ids.iter().map(|id| self.by_change[id].clone()).collect();
        assert_eq!(
            selected.sessions.keys().cloned().collect::<BTreeSet<_>>(),
            expected
        );
        assert_eq!(selected.navigation_summaries.len(), expected.len());
        assert!(selected.turns.is_empty());
        assert!(selected.anchors.is_empty());
        assert!(selected.definition_proposals.is_empty());
        assert!(selected.definition_save_commands.is_empty());
        assert!(selected.command_outcomes.is_empty());
        assert!(selected.message_queues.is_empty());
        self.loaded.borrow_mut().push(ids.to_vec());
        selected.read_change_activity(project, ids, scope)
    }
}

#[test]
fn bounded_surface_selects_rail_cursor_before_session_loading_and_ignores_historical_payloads() {
    let fixture = Fixture::new(1);
    let before = fixture.all();
    let mut store = before.clone();
    let mut authority = crate::authority_storage::AuthorityRepository::open_project(
        &fixture.path,
        &fixture.project,
    )
    .unwrap();
    let mut by_change = BTreeMap::new();
    for i in 0..121 {
        let change = authority
            .create_change(
                &fixture.project,
                CommandId::from(format!("summary:{i}")),
                CreateChangeInput {
                    title: format!("summary:{i}"),
                    ..Default::default()
                },
            )
            .unwrap();
        let session = store
            .open_change_session(
                &fixture.project,
                change.id.clone(),
                vec![],
                crate::authority::Stage::Draft,
                None,
                "codex".into(),
                format!("summary-session:{i}"),
            )
            .unwrap();
        history(&mut store, &session.id, 8);
        store.seed_test_anchor(
            &session.id,
            &format!("summary-human:{i}"),
            SessionAnchorKind::UserMessage,
            None,
        );
        by_change.insert(change.id, session.id);
    }
    store
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let rail = ChangeListQuery {
        active_only: true,
        limit: 50,
        ..Default::default()
    };
    let board = ChangeListQuery {
        stage: Some(crate::authority::Stage::Draft),
        limit: 7,
        ..Default::default()
    };
    let source = Source {
        fixture: &fixture,
        by_change: &by_change,
        loaded: RefCell::new(vec![]),
    };
    let first = authority
        .query_project_surface(&fixture.project, &[board.clone()], &rail, "bounds", &source)
        .unwrap();
    let mut cursor = None;
    let mut seen = BTreeSet::new();
    for _ in 0..2 {
        let groups = authority
            .query_rail_change_page(&fixture.project, cursor, "rail-scope", &source)
            .unwrap();
        assert_eq!(groups.items.len(), 10);
        assert!(groups.items.iter().all(|group| group.work_round.is_none()));
        let ids: Vec<_> = groups
            .items
            .iter()
            .map(|group| group.change.id.clone())
            .collect();
        assert!(ids.iter().all(|id| seen.insert(id.clone())));
        let family = fixture.read(SessionReadScope::RailChangeFamilies(ids.clone()));
        assert_eq!(
            family.sessions.keys().cloned().collect::<BTreeSet<_>>(),
            ids.iter().map(|id| by_change[id].clone()).collect()
        );
        cursor = groups.next_cursor;
        assert!(cursor.is_some());
    }
    let first_ids = source.loaded.borrow()[1].clone();
    assert_eq!(
        source
            .loaded
            .borrow()
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![7, 50]
    );
    let next = ChangeListQuery {
        cursor: first.rail.unwrap().next_cursor,
        ..rail.clone()
    };
    source.loaded.borrow_mut().clear();
    let second = authority
        .query_project_surface(&fixture.project, &[board.clone()], &next, "bounds", &source)
        .unwrap();
    let second_ids = source.loaded.borrow()[1].clone();
    assert!(first_ids.iter().all(|id| !second_ids.contains(id)));
    assert_eq!(second.rail.unwrap().items.len(), 50);
    assert_eq!(
        source
            .loaded
            .borrow()
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>(),
        vec![7, 50]
    );
    let off_page = by_change
        .keys()
        .find(|id| !first_ids.contains(id) && !second_ids.contains(id))
        .unwrap();
    let db = open_project(&fixture.path, &fixture.project, true).unwrap();
    db.execute(
        "UPDATE sessions SET status='broken-unselected-session' WHERE id=?",
        [by_change[off_page].as_str()],
    )
    .unwrap();
    db.execute("UPDATE turns SET intent_snapshot='broken-history'", [])
        .unwrap();
    let selected_id = &by_change[&first_ids[0]];
    source.loaded.borrow_mut().clear();
    let page = authority
        .query_project_surface(&fixture.project, &[], &rail, "bounds", &source)
        .unwrap();
    assert_eq!(page.rail.unwrap().items.len(), 50);
    assert_eq!(source.loaded.borrow()[0].len(), 50);
    let selected = fixture.read(SessionReadScope::Navigation(first_ids.clone()));
    let facts = selected.navigation_facts(&selected.session(selected_id).unwrap());
    assert_eq!(
        facts.event_count,
        store
            .navigation_facts(&store.session(selected_id).unwrap())
            .event_count
    );
    assert_eq!(
        facts.unread_count,
        store
            .navigation_facts(&store.session(selected_id).unwrap())
            .unread_count
    );
    assert!(!facts.has_definition_history);
    assert!(facts.established);
    assert!(selected.turns.is_empty() && selected.anchors.is_empty());
    assert_eq!(selected.sessions.len(), 50);
    assert!(
        SessionStore::read_project_scope(
            &fixture.path,
            &fixture.project,
            &SessionReadScope::Family(selected_id.clone())
        )
        .is_err()
    );
    for i in 121..181 {
        let change = authority
            .create_change(
                &fixture.project,
                CommandId::from(format!("summary:{i}")),
                CreateChangeInput {
                    title: format!("summary:{i}"),
                    ..Default::default()
                },
            )
            .unwrap();
        db.execute("INSERT INTO sessions SELECT ?1,session_space,subject_kind,?2,created_stage,attempt_id,adapter,title,input_model,input_reasoning_effort,input_service_tier,status,revision,last_error,provider_session_id,provider_workspace,last_read_sequence,intent_trigger,parent_session_id,delegated_from_turn_id,delegated_task,delegated_order,delegated_workspace FROM sessions WHERE id=?3", (format!("extra:{i}"),change.id.as_str(),selected_id.as_str())).unwrap();
    }
    let after_growth = fixture.read(SessionReadScope::Navigation(first_ids));
    assert_eq!(after_growth.sessions.len(), 50);
    assert_eq!(after_growth.navigation_summaries.len(), 50);
    assert!(after_growth.turns.is_empty() && after_growth.anchors.is_empty());
}

#[test]
fn summary_activity_unread_and_pending_child_match_canonical_domain_facts() {
    let fixture = Fixture::new(1);
    let before = fixture.all();
    let mut canonical = before.clone();
    let mut authority = crate::authority_storage::AuthorityRepository::open_project(
        &fixture.path,
        &fixture.project,
    )
    .unwrap();
    let change = authority
        .create_change(
            &fixture.project,
            CommandId::from("activity-summary".to_owned()),
            CreateChangeInput {
                title: "activity".into(),
                ..Default::default()
            },
        )
        .unwrap();
    let root = canonical
        .open_change_session(
            &fixture.project,
            change.id.clone(),
            vec![],
            crate::authority::Stage::Draft,
            None,
            "codex".into(),
            "activity-session".into(),
        )
        .unwrap()
        .id;
    history(&mut canonical, &root, 2);
    let turn = begin(&mut canonical, &root, "active-summary");
    canonical.mark_turn_running(&turn).unwrap();
    canonical.seed_test_anchor(
        &root,
        "human-summary",
        SessionAnchorKind::HumanCommand,
        None,
    );
    canonical
        .sessions
        .get_mut(&root)
        .unwrap()
        .last_read_sequence = Some(1);
    let child = canonical
        .admit_delegated_session(
            &root,
            &turn,
            "pending-child",
            "Inspect",
            "codex",
            "model",
            None,
            None,
        )
        .unwrap()
        .session
        .id;
    canonical
        .submit_interaction(
            "open-summary-question",
            &root,
            Some(&turn),
            InteractionKind::Questions,
            serde_json::json!({}),
            false,
        )
        .unwrap();
    canonical
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let summary = fixture.read(SessionReadScope::ChangeSummaries(vec![change.id.clone()]));
    assert_eq!(summary.sessions.len(), 2);
    for id in [&root, &child] {
        let session = summary.session(id).unwrap();
        assert_eq!(
            summary.navigation_facts(&session),
            canonical.navigation_facts(&session)
        );
        assert_eq!(
            crate::change_runtime::SessionRuntime::build(session.clone(), &summary),
            crate::change_runtime::SessionRuntime::build(session, &canonical)
        );
    }
    assert_eq!(summary.interactions_for_change(&change.id).len(), 1);
    let rail = fixture.read(SessionReadScope::RailChangeFamilies(vec![
        change.id.clone(),
    ]));
    assert!(rail.interactions_for_change(&change.id).is_empty());
    for id in [&root, &child] {
        let session = rail.session(id).unwrap();
        let actual = rail.navigation_facts(&session);
        let expected = summary.navigation_facts(&session);
        assert_eq!(
            (actual.established, actual.active_turn, actual.unread_count),
            (
                expected.established,
                expected.active_turn,
                expected.unread_count
            )
        );
    }

    assert!(summary.turns.is_empty() && summary.anchors.is_empty());
}

#[test]
fn registered_revision_adds_history_only_to_its_source_after_reopen() {
    use crate::authority::Stage;

    let fixture = Fixture::new(1);
    let before = fixture.all();
    let mut sessions = before.clone();
    let change = ChangeId::from("shared-change".to_owned());
    let mut open = |id: &str| {
        sessions
            .open_change_session(
                &fixture.project,
                change.clone(),
                vec![],
                Stage::Running,
                None,
                "codex".into(),
                id.to_owned(),
            )
            .unwrap()
    };
    let source = open("revision-source");
    let sibling = open("same-change-sibling");
    assert!(!sessions.navigation_facts(&source).has_definition_history);
    let revision = sessions
        .submit_interaction(
            "registered-revision",
            &source.id,
            None,
            InteractionKind::DefinitionRevision,
            serde_json::json!({"kind":"definitionRevision","arguments":{
                "proposalRevision":5, "proposalFingerprint":"exact", "submissionFingerprint":"submission"
            }}),
            false,
        )
        .unwrap();
    let question = sessions
        .submit_interaction(
            "question-only",
            &sibling.id,
            None,
            InteractionKind::Questions,
            serde_json::json!({}),
            false,
        )
        .unwrap();
    assert!(sessions.navigation_facts(&source).has_definition_history);
    assert!(!sessions.navigation_facts(&sibling).has_definition_history);
    let revision = sessions
        .process_interaction(
            &revision.interaction_id,
            revision.revision,
            crate::session::InteractionResult::Ignored,
        )
        .unwrap();
    sessions
        .process_interaction(
            &question.interaction_id,
            question.revision,
            crate::session::InteractionResult::Ignored,
        )
        .unwrap();
    sessions
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();

    let summary = fixture.read(SessionReadScope::Navigation(vec![change]));
    assert!(summary.navigation_facts(&source).has_definition_history);
    assert!(!summary.navigation_facts(&sibling).has_definition_history);
    assert!(summary.interactions.is_empty());

    let reopened = fixture.read(SessionReadScope::Family(source.id.clone()));
    assert_eq!(
        reopened.interactions_for_session(&source.id),
        vec![revision]
    );
}

#[test]
fn project_session_page_batches_finished_children_and_errors_after_root_limit() {
    let fixture = Fixture::new(1);
    let before = fixture.all();
    let mut store = before.clone();
    let mut families = BTreeMap::new();
    for index in 0..11 {
        let root = open_session(&mut store, &fixture.project, &format!("global:{index}"));
        let turn = begin(&mut store, &root, &format!("global-turn:{index}"));
        store.seed_test_anchor(
            &root,
            &format!("human:{index}"),
            SessionAnchorKind::HumanCommand,
            None,
        );
        let mut children = Vec::new();
        for order in 1..=3 {
            let child = store
                .admit_delegated_session(
                    &root,
                    &turn,
                    &format!("delegate:{index}:{order}"),
                    "已完成的子任务",
                    "codex",
                    "model",
                    None,
                    None,
                )
                .unwrap()
                .session;
            store
                .bind_delegated_workspace(
                    &child.id,
                    fixture._root.path().to_string_lossy().into_owned(),
                )
                .unwrap();
            let child_turn = begin(
                &mut store,
                &child.id,
                initial_delegated_turn_id(&child.id).as_str(),
            );
            store
                .finish_turn(&child_turn, AgentTurnStatus::Completed, None, None, 2)
                .unwrap();
            if order == 3 {
                store.sessions.get_mut(&child.id).unwrap().status = SessionStatus::Archived;
            } else {
                children.push(child.id);
            }
        }
        store
            .finish_turn(&turn, AgentTurnStatus::Completed, None, None, 2)
            .unwrap();
        store
            .record_connection(
                &root,
                format!("connection:{index}"),
                store.session(&root).unwrap().revision,
                SessionStatus::Disconnected,
                Some("root failed".into()),
            )
            .unwrap();
        families.insert(root, children);
    }
    store
        .persist_project_delta(&fixture.path, &fixture.project, &before)
        .unwrap();
    let db = open_project(&fixture.path, &fixture.project, true).unwrap();
    let last = families.last_key_value().unwrap().1.last().unwrap();
    db.execute(
        "UPDATE sessions SET status='unreadable-off-page' WHERE id=?",
        [last.as_str()],
    )
    .unwrap();
    db.execute("UPDATE turns SET phase='unreadable-history'", [])
        .unwrap();
    let first = SessionStore::project_session_list_in(&db, &fixture.project, None).unwrap();
    assert_eq!(first.sessions.len(), 10);
    assert_eq!(
        first.next_cursor.as_ref().unwrap().session_id,
        first.sessions[9].session.id
    );
    db.execute(
        "UPDATE sessions SET status='\"disconnected\"' WHERE id=?",
        [last.as_str()],
    )
    .unwrap();
    let next =
        SessionStore::project_session_list_in(&db, &fixture.project, first.next_cursor.as_ref())
            .unwrap();
    assert_eq!(next.sessions.len(), 1);
    assert!(next.next_cursor.is_none());
    assert!(first.active_session_ids.is_empty() && next.active_session_ids.is_empty());
    for row in first.sessions.iter().chain(&next.sessions) {
        assert_eq!(row.session.last_error.as_deref(), Some("root failed"));
        assert_eq!(
            row.children
                .iter()
                .map(|c| c.id.clone())
                .collect::<Vec<_>>(),
            families.remove(&row.session.id).unwrap()
        );
        assert!(
            row.children
                .iter()
                .all(|child| child.parent_session_id.as_ref() == Some(&row.session.id))
        );
        let json = serde_json::to_value(row).unwrap();
        assert_eq!(json["session"]["lastError"], "root failed");
        assert_eq!(json["children"][0]["delegatedTask"], "已完成的子任务");
        assert!(!json.to_string().contains("unreadable-history"));
    }
    assert!(families.is_empty());
    db.execute(
        "UPDATE sessions SET last_error=NULL WHERE parent_session_id IS NULL",
        [],
    )
    .unwrap();
    db.execute(
        "UPDATE sessions SET status='\"archived\"' WHERE parent_session_id IS NOT NULL",
        [],
    )
    .unwrap();
    let restored =
        SessionStore::project_session_list_in(&db, &fixture.project, first.next_cursor.as_ref())
            .unwrap();
    assert_eq!(restored.sessions.len(), 1);
    let root = serde_json::to_value(&restored.sessions[0]).unwrap();
    assert_eq!(root["session"].as_object().unwrap().len(), 4);
    assert!(root.get("children").is_none());
}
