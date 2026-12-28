#![cfg(test)]
use super::*;
use crate::authority_storage::AuthorityReader;
use std::sync::{Arc, Barrier};

fn input() -> CreateChangeInput {
    CreateChangeInput {
        title: "SQL creation".into(),
        description: "Preserve command semantics".into(),
        destination_ref: Some("main".into()),
        ..Default::default()
    }
}
fn project() -> ProjectId {
    ProjectId::from("p".to_string())
}
fn command(id: &str) -> CommandId {
    CommandId::from(id.to_string())
}
fn count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn short_identity_atomic_creation_and_original_response_replay() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("authority.sqlite3");
    assert!(AuthorityRepository::open(&path).is_err());
    assert!(!path.exists());
    let mut repo = AuthorityRepository::create_project(&path, &project()).unwrap();
    assert!(AuthorityRepository::create_project(&path, &project()).is_err());
    let created = repo
        .create_change(&project(), command("one"), input())
        .unwrap();
    let suffix = created.id.as_str().strip_prefix("change:").unwrap();
    assert_eq!(suffix.len(), 12);
    assert!(
        suffix
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );
    assert_eq!(
        created.workspace.id.as_ref().unwrap().as_str(),
        format!("workspace-{suffix}")
    );
    assert_eq!(
        AuthorityReader::open_project(&path, &project())
            .unwrap()
            .change(created.id.as_str())
            .unwrap(),
        Some(created.clone())
    );
    repo.db
        .execute(
            "UPDATE changes SET title='Edited',revision=1 WHERE id=?1",
            [created.id.as_str()],
        )
        .unwrap();
    assert_eq!(
        repo.create_change(&project(), command("one"), input())
            .unwrap(),
        created
    );
    let mut changed = input();
    changed.title = "Other".into();
    assert!(matches!(
        repo.create_change(&project(), command("one"), changed),
        Err(AuthorityError::CommandPayloadMismatch(_))
    ));
    let other = repo
        .create_change(&project(), command("two"), input())
        .unwrap();
    assert_ne!(other.id, created.id);
    assert_ne!(other.workspace.id, created.workspace.id);
    assert_eq!(other.title, "SQL creation");
    assert_eq!(count(&repo.db, "changes"), 2);
    assert_eq!(count(&repo.db, "authority_command_receipts"), 2);
    drop(repo);
    let mut reopened = AuthorityRepository::open(&path).unwrap();
    assert_eq!(
        reopened
            .create_change(&project(), command("one"), input())
            .unwrap(),
        created
    );
}

#[test]
fn assignment_is_atomic_and_replay_preserves_the_new_home() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("placement.sqlite3");
    let mut repo = AuthorityRepository::create_project(&path, &project()).unwrap();
    repo.db.execute_batch("INSERT INTO exploration_profiles(id,name) VALUES('n','Nova');
        INSERT INTO exploration_spaces(id,owner,title,created,provisional) VALUES('a','n','A',1,0),('b','n','B',2,0);").unwrap();
    let placed = |id: &str| CreateChangeInput {
        initial_space: Some(id.into()),
        ..input()
    };
    assert!(
        repo.create_change(&project(), command("bad"), placed("missing"))
            .is_err()
    );
    assert_eq!(count(&repo.db, "changes"), 0);
    let change = repo
        .create_change(&project(), command("one"), placed("a"))
        .unwrap();
    assert_eq!(
        repo.db
            .execute(
                "UPDATE exploration_change_homes SET space='b' WHERE space='a'",
                []
            )
            .unwrap(),
        1
    );
    assert_eq!(
        repo.creation_command_receipt(&project(), &command("one"))
            .unwrap(),
        Some(change.clone())
    );
    assert_eq!(
        repo.create_change(&project(), command("one"), placed("a"))
            .unwrap(),
        change
    );
    assert!(
        repo.create_change(&project(), command("one"), placed("b"))
            .is_err()
    );
    assert_eq!(
        repo.db
            .query_row("SELECT space FROM exploration_change_homes", [], |r| r
                .get::<_, String>(
                0
            ))
            .unwrap(),
        "b"
    );
}

#[test]
fn concurrent_distinct_create_commands_commit_independent_drafts_and_receipts() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("authority.sqlite3");
    drop(AuthorityRepository::create_project(&path, &project()).unwrap());
    let barrier = Arc::new(Barrier::new(8));
    let threads: Vec<_> = (0..8)
        .map(|n| {
            let path = path.clone();
            let barrier = barrier.clone();
            std::thread::spawn(move || {
                let mut repo = AuthorityRepository::open(&path).unwrap();
                barrier.wait();
                repo.create_change(&project(), command(&format!("parallel-{n}")), input())
                    .unwrap()
            })
        })
        .collect();
    let results: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(
        results
            .iter()
            .map(|result| result.id.clone())
            .collect::<std::collections::BTreeSet<_>>()
            .len(),
        8
    );
    let repo = AuthorityRepository::open(&path).unwrap();
    assert_eq!(count(&repo.db, "changes"), 8);
    assert_eq!(count(&repo.db, "authority_command_receipts"), 8);
}

#[test]
fn concurrent_expected_revision_writes_commit_one_object_and_one_event() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("authority.sqlite3");
    let mut setup = AuthorityRepository::create_project(&path, &project()).unwrap();
    let draft = setup
        .create_change(&project(), command("create"), input())
        .unwrap();
    drop(setup);
    let barrier = Arc::new(Barrier::new(3));
    let workers: Vec<_> = ["left", "right"]
        .into_iter()
        .map(|side| {
            let path = path.clone();
            let draft = draft.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                let mut repo = AuthorityRepository::open_project(&path, &project()).unwrap();
                barrier.wait();
                repo.update_change_draft(
                    &project(),
                    &draft.id,
                    command(side),
                    draft.revision,
                    format!("{side} title"),
                    format!("{side} description"),
                    vec![],
                    vec![],
                    vec![],
                    Some("main".into()),
                )
            })
        })
        .collect();
    barrier.wait();
    let outcomes: Vec<_> = workers
        .into_iter()
        .map(|worker| worker.join().unwrap())
        .collect();
    assert_eq!(outcomes.iter().filter(|result| result.is_ok()).count(), 1);
    let winner = outcomes.into_iter().find_map(Result::ok).unwrap();
    let reopened = AuthorityRepository::open_project(&path, &project()).unwrap();
    let persisted = reopened.change(&project(), &draft.id).unwrap();
    assert_eq!(persisted, winner);
    assert_eq!(persisted.revision, draft.revision + 1);
    let history = reopened
        .change_history(&project(), &draft.id, &Default::default())
        .unwrap();
    assert_eq!(
        history
            .items
            .iter()
            .filter(|event| event.kind == "draftUpdated")
            .count(),
        1
    );
    assert_eq!(history.items.len(), 2);
}

#[test]
fn collisions_are_bounded_and_retired_identity_is_never_reallocated() {
    let temp = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&temp.path().join("authority.sqlite3"), &project())
            .unwrap();
    let first = repo
        .create_change_using(&project(), command("one"), input(), |_| {
            Ok("111111111111".into())
        })
        .unwrap();
    repo.db.execute("INSERT INTO change_cleanup_progress(request_key,project_id,change_id,expected_revision,kind,completed_json,failure,result_json) VALUES ('retired','p','change:222222222222',0,'remove','[]',NULL,?1)", [serde_json::to_string(&first).unwrap()]).unwrap();
    let mut next = input();
    next.title = "Another".into();
    let mut candidates = ["111111111111", "222222222222", "333333333333"].into_iter();
    let result = repo
        .create_change_using(&project(), command("next"), next.clone(), |_| {
            Ok(candidates.next().unwrap().into())
        })
        .unwrap();
    assert_eq!(result.id.as_str(), "change:333333333333");
    next.title = "Exhaustion".into();
    let mut calls = 0;
    assert!(
        repo.create_change_using(&project(), command("exhaust"), next, |_| {
            calls += 1;
            Ok("111111111111".into())
        })
        .is_err()
    );
    assert_eq!(calls, 32);
    assert_eq!(count(&repo.db, "changes"), 2);
    assert_eq!(count(&repo.db, "authority_command_receipts"), 2);
}

#[test]
fn late_receipt_failure_rolls_back_parent_children_and_allows_retry() {
    let temp = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&temp.path().join("authority.sqlite3"), &project())
            .unwrap();
    repo.configure_test_writer("CREATE TEMP TRIGGER fail_receipt BEFORE INSERT ON authority_command_receipts BEGIN SELECT RAISE(ABORT,'injected receipt failure'); END;").unwrap();
    assert!(
        repo.create_change(&project(), command("retry"), input())
            .is_err()
    );
    for table in [
        "changes",
        "change_definitions",
        "change_context_links",
        "authority_command_receipts",
    ] {
        assert_eq!(count(&repo.db, table), 0);
    }
    repo.configure_test_writer("DROP TRIGGER fail_receipt")
        .unwrap();
    repo.create_change(&project(), command("retry"), input())
        .unwrap();
    assert_eq!(count(&repo.db, "changes"), 1);
}

#[test]
fn imported_long_identity_replays_original_command_without_content_reuse() {
    let temp = tempfile::tempdir().unwrap();
    let mut legacy = AuthorityStore::default();
    let initial = input();
    let old = legacy
        .create_change_input(
            &project(),
            command("old"),
            initial.clone(),
            ChangeId::from(format!("change:{}", "a".repeat(64))),
            false,
        )
        .unwrap();
    legacy.changes.get_mut(&old.id).unwrap().stage = Stage::Cancelled;
    let source = temp.path().join("authority.json");
    let db = temp.path().join("authority.sqlite3");
    legacy.persist(&source).unwrap();
    crate::project_storage::ProjectDatabase::create(&db, &project()).unwrap();
    let mut connection = Connection::open(&db).unwrap();
    AuthorityRepository::import_project_records(&mut connection, &project(), &legacy).unwrap();
    drop(connection);
    let original_bytes = std::fs::read(&source).unwrap();
    let mut repo = AuthorityRepository::open(&db).unwrap();
    assert_eq!(
        repo.create_change(&project(), command("old"), initial.clone())
            .unwrap(),
        old
    );
    let same = repo
        .create_change(&project(), command("new-command"), initial)
        .unwrap();
    assert_ne!(same.id, old.id);
    assert_ne!(same.workspace, old.workspace);
    assert_eq!(count(&repo.db, "changes"), 2);
    assert_eq!(std::fs::read(&source).unwrap(), original_bytes);
}

#[test]
fn unrelated_corrupt_material_is_not_loaded_and_context_guards_are_preserved() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("authority.sqlite3");
    let mut repo = AuthorityRepository::create_project(&path, &project()).unwrap();
    let old = repo
        .create_change(&project(), command("old"), input())
        .unwrap();
    repo.configure_test_writer("PRAGMA ignore_check_constraints=ON; UPDATE change_definitions SET documents_json='corrupt'; UPDATE authority_command_receipts SET outcome_json='corrupt'; PRAGMA ignore_check_constraints=OFF;").unwrap();
    let another = CreateChangeInput {
        title: "Unrelated".into(),
        ..input()
    };
    repo.create_change(&project(), command("unrelated"), another.clone())
        .unwrap();
    let mut bad = another;
    bad.context_change_ids = vec![old.id];
    assert!(
        repo.create_change(&project(), command("bad-reference"), bad)
            .is_err()
    );
    let mut duplicate = input();
    duplicate.context_change_ids = vec![
        ChangeId::from("missing".to_string());
        crate::session_context::CONTEXT_CHANGE_LIMIT + 1
    ];
    assert!(matches!(
        repo.create_change(&project(), command("oversized"), duplicate),
        Err(AuthorityError::InvalidContextChanges(_))
    ));
    assert_eq!(count(&repo.db, "changes"), 2);
}

#[test]
fn deferred_commit_failure_keeps_all_creation_facts_absent() {
    let temp = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&temp.path().join("authority.sqlite3"), &project())
            .unwrap();
    repo.configure_test_writer("CREATE TEMP TRIGGER break_commit AFTER INSERT ON authority_command_receipts BEGIN INSERT INTO change_context_links VALUES (json_extract(NEW.outcome_json,'$.Change.id'),'missing',0); END;").unwrap();
    assert!(
        repo.create_change(&project(), command("commit-failure"), input())
            .is_err()
    );
    assert!(repo.db.is_autocommit());
    for table in [
        "changes",
        "change_definitions",
        "change_context_links",
        "authority_command_receipts",
    ] {
        assert_eq!(count(&repo.db, table), 0);
    }
    repo.configure_test_writer("DROP TRIGGER break_commit")
        .unwrap();
    repo.create_change(&project(), command("commit-failure"), input())
        .unwrap();
}

#[test]
fn completed_local_rework_does_not_leave_context_admission_fenced() {
    let temp = tempfile::tempdir().unwrap();
    let mut store = AuthorityStore::default();
    let change = store
        .create_change_input(
            &project(),
            command("context"),
            input(),
            ChangeId::from("change:context".to_string()),
            false,
        )
        .unwrap();
    store.changes.get_mut(&change.id).unwrap().stage = Stage::Ready;
    store
        .commit_rework(&project(), &change.id, command("rework"), 0)
        .unwrap();
    let mut repo = AuthorityRepository::create_project_database(
        &temp.path().join("authority.sqlite3"),
        &project(),
        &store,
    )
    .unwrap();
    let request = CreateChangeInput {
        title: "References settled Rework".into(),
        context_change_ids: vec![change.id],
        ..input()
    };
    assert!(
        repo.create_change(&project(), command("reference"), request)
            .is_ok()
    );
}

#[test]
fn sql_creation_preserves_validation_and_rejects_foreign_import() {
    let temp = tempfile::tempdir().unwrap();
    let mut legacy = AuthorityStore::default();
    let other = legacy
        .create_change(
            &ProjectId::from("other-project".to_string()),
            command("other"),
            "Other".into(),
        )
        .unwrap();
    let path = temp.path().join("project.sqlite3");
    crate::project_storage::ProjectDatabase::create(&path, &project()).unwrap();
    let mut connection = Connection::open(&path).unwrap();
    assert!(
        AuthorityRepository::import_project_records(&mut connection, &project(), &legacy).is_err()
    );
    drop(connection);
    let mut repo = AuthorityRepository::open_project(&path, &project()).unwrap();
    let missing = ChangeId::from("missing".to_string());
    let requests = [
        CreateChangeInput {
            title: " ".into(),
            context_change_ids: vec![missing.clone()],
            ..input()
        },
        CreateChangeInput {
            requirement_keys: vec!["r".into()],
            ..input()
        },
        CreateChangeInput {
            context_change_ids: vec![other.id.clone()],
            ..input()
        },
        CreateChangeInput {
            context_change_ids: vec![missing.clone()],
            ..input()
        },
        CreateChangeInput {
            context_change_ids: vec![missing; crate::session_context::CONTEXT_CHANGE_LIMIT + 1],
            ..input()
        },
    ];
    for (n, request) in requests.into_iter().enumerate() {
        let command = command(&format!("invalid-{n}"));
        let expected = AuthorityStore::default()
            .create_change_input(
                &project(),
                command.clone(),
                request.clone(),
                ChangeId::from("change:invalid".to_string()),
                false,
            )
            .unwrap_err();
        let actual = repo
            .create_change(&project(), command, request)
            .unwrap_err();
        assert_eq!(actual.to_string(), expected.to_string());
    }
    assert_eq!(count(&repo.db, "changes"), 0);
    assert_eq!(count(&repo.db, "authority_command_receipts"), 0);
}

#[test]
fn creation_receipt_replays_exact_partial_result_without_observing_new_head() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let mut repository = AuthorityRepository::create_project(&path, &project()).unwrap();
    assert!(
        repository
            .creation_command_receipt(&project(), &command("save-created"))
            .unwrap()
            .is_none()
    );
    let created = repository
        .create_change_observed(
            &project(),
            command("save-created"),
            input(),
            "main".into(),
            "prepared-commit".into(),
        )
        .unwrap();
    repository
        .db
        .execute(
            "UPDATE changes SET title='Later intent',revision=revision+1 WHERE id=?1",
            [created.id.as_str()],
        )
        .unwrap();
    drop(repository);
    let repository = AuthorityRepository::open_project(&path, &project()).unwrap();
    assert_eq!(
        repository
            .creation_command_receipt(&project(), &command("save-created"))
            .unwrap(),
        Some(created)
    );
    assert!(
        repository
            .creation_command_receipt(
                &ProjectId::from("wrong".to_string()),
                &command("save-created")
            )
            .is_err()
    );
}

fn finish_plan_cleanup(
    repo: &mut AuthorityRepository,
    change: &ChangeRecord,
    kind: cleanup::CleanupKind,
) {
    let request = repo
        .update_change(&project(), &change.id, &[], &[], |store| {
            store
                .begin_cleanup(&project(), &change.id, change.revision, kind)
                .map_err(Into::into)
        })
        .unwrap();
    let key = request.key();
    repo.update_change(&project(), &change.id, &[], &[], |store| {
        for step in cleanup::CleanupStep::ORDER {
            store.acknowledge_cleanup_step(&key, step)?;
        }
        store.finish_cleanup(&key).map_err(Into::into)
    })
    .unwrap();
}

fn cancel(repo: &mut AuthorityRepository, change: &ChangeRecord) -> ChangeRecord {
    finish_plan_cleanup(repo, change, cleanup::CleanupKind::Delete);
    repo.change(&project(), &change.id).unwrap()
}

fn new_plan_observation() -> DraftGitObservation {
    DraftGitObservation {
        restoration: None,
        ref_name: "new-target".into(),
        commit: "new-commit".into(),
    }
}

#[test]
fn cancelled_plan_creates_independent_drafts_and_replays_after_reopen_and_source_removal() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let mut repo = AuthorityRepository::create_project(&path, &project()).unwrap();
    let source = repo
        .create_change(&project(), command("original"), input())
        .unwrap();
    let source = repo
        .update_change(&project(), &source.id, &[], &[], |store| {
            store
                .add_draft_requirement(
                    &project(),
                    &source.id,
                    command("visual"),
                    source.revision,
                    RequirementDefinition {
                        kind: RequirementKind::VisualResult,
                        spec: "visual".into(),
                        operation: RequirementOperation::Added,
                        content: "Show a confirmation".into(),
                        scenarios: vec![],
                    },
                )
                .map_err(Into::into)
        })
        .unwrap();
    let source = repo
        .update_change(&project(), &source.id, &[], &[], |store| {
            let mut next = store.changes[&source.id].clone();
            let documents = DefinitionDocuments {
                references: Vec::new(),
                files: Vec::new(),
                contexts: Vec::new(),
                proposal: "Plan".into(),
                design: "Design".into(),
                tasks: "Tasks".into(),
                specs: vec![],
            };
            next.definition_documents = Some(documents);
            next.definition_fingerprint = Some("validated-for-source".into());
            let mut derived = next.requirements[0].clone();
            derived.kind = RequirementKind::OpenSpec;
            derived.id = RequirementId::from("derived".to_owned());
            next.requirement_keys.push(derived.id.as_str().to_owned());
            next.requirements.push(derived);
            next.created_at_ms = Some(1);
            store.changes.insert(next.id.clone(), next.clone());
            Ok(next)
        })
        .unwrap();
    let cancelled = cancel(&mut repo, &source);
    let first = repo
        .create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy"),
            new_plan_observation(),
        )
        .unwrap();
    let second = repo
        .create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy-again"),
            new_plan_observation(),
        )
        .unwrap();
    assert_ne!(first.id, source.id);
    assert_ne!(first.id, second.id);
    assert_ne!(first.workspace.id, source.workspace.id);
    assert!(first.created_at_ms.unwrap() > source.created_at_ms.unwrap());
    assert_eq!(first.stage, Stage::Draft);
    assert_eq!(first.stage_entered_at_ms, first.created_at_ms);
    assert_eq!(first.workspace.state, WorkspaceState::Planned);
    assert_eq!(first.title, source.title);
    assert_eq!(first.description, source.description);
    assert_eq!(first.definition_documents, source.definition_documents);
    assert!(first.definition_fingerprint.is_none());
    assert_eq!(first.destination_ref.as_deref(), Some("new-target"));
    assert_eq!(first.observation, Some(new_plan_observation()));
    assert_eq!(
        repo.creation_outcome(&project(), &command("copy")).unwrap(),
        Some(first.clone()),
        "the original creation command reads its own Draft even though the payload basis differs from a form creation"
    );
    let basis = repo
        .draft_start_basis(&project(), &first.id, first.revision)
        .unwrap()
        .unwrap();
    assert_eq!(basis.destination_ref, first.destination_ref);
    assert_eq!(basis.observation, first.observation);
    assert_eq!(first.requirements.len(), 1);
    assert_eq!(
        first.requirements[0].content,
        source.requirements[0].content
    );
    assert_eq!(first.requirements[0].change_id, first.id);
    assert_ne!(first.requirements[0].id, source.requirements[0].id);
    assert_eq!(repo.change(&project(), &source.id).unwrap(), cancelled);
    assert_eq!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy"),
            new_plan_observation(),
        )
        .unwrap(),
        first,
        "the original command replays its committed draft"
    );
    finish_plan_cleanup(&mut repo, &cancelled, cleanup::CleanupKind::Remove);
    drop(repo);

    let mut repo = AuthorityRepository::open_project(&path, &project()).unwrap();
    assert_eq!(
        repo.cancelled_plan_draft_receipt(
            &project(),
            &source.id,
            cancelled.revision,
            &command("copy")
        )
        .unwrap(),
        Some(first.clone())
    );
    assert_eq!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy"),
            DraftGitObservation {
                restoration: None,
                ref_name: "later-target".into(),
                commit: "later-commit".into()
            },
        )
        .unwrap(),
        first
    );
    assert!(matches!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("fresh"),
            new_plan_observation(),
        ),
        Err(AuthorityError::ChangeNotFound(_))
    ));
    assert_eq!(count(&repo.db, "changes"), 2);
    assert_eq!(count(&repo.db, "change_history_events"), 2);
}

#[test]
fn cancelled_plan_checks_revision_and_cleanup_and_rolls_back_history_failure() {
    let dir = tempfile::tempdir().unwrap();
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite"), &project())
            .unwrap();
    let source = repo
        .create_change(&project(), command("original"), input())
        .unwrap();
    assert!(matches!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            source.revision,
            command("copy"),
            new_plan_observation(),
        ),
        Err(AuthorityError::InvalidTransition { .. })
    ));
    let cancelled = cancel(&mut repo, &source);
    assert_eq!(cancelled.revision, source.revision);
    assert!(matches!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision + 1,
            command("copy"),
            new_plan_observation(),
        ),
        Err(AuthorityError::StaleRevision { .. })
    ));
    let count_before = |repo: &AuthorityRepository| {
        [
            "changes",
            "authority_command_receipts",
            "change_history_events",
        ]
        .map(|table| count(&repo.db, table))
    };
    let before = count_before(&repo);
    repo.configure_test_writer("CREATE TEMP TRIGGER fail_history BEFORE INSERT ON change_history_events BEGIN SELECT RAISE(ABORT,'injected history failure'); END;").unwrap();
    assert!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy"),
            new_plan_observation(),
        )
        .is_err()
    );
    assert_eq!(count_before(&repo), before);
    repo.configure_test_writer("DROP TRIGGER fail_history")
        .unwrap();
    let first = repo
        .create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy"),
            new_plan_observation(),
        )
        .unwrap();
    repo.update_change(&project(), &source.id, &[], &[], |store| {
        store
            .begin_cleanup(
                &project(),
                &source.id,
                cancelled.revision,
                cleanup::CleanupKind::Remove,
            )
            .map_err(Into::into)
    })
    .unwrap();
    let before = count_before(&repo);
    assert!(matches!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("new"),
            new_plan_observation(),
        ),
        Err(AuthorityError::CleanupConflict { .. })
    ));
    assert_eq!(count_before(&repo), before);
    assert_eq!(
        repo.create_draft_from_cancelled_plan(
            &project(),
            &source.id,
            cancelled.revision,
            command("copy"),
            new_plan_observation(),
        )
        .unwrap(),
        first
    );
}

#[test]
fn file_restoration_survives_reopen_without_reinterpreting_ordinary_drafts() {
    let root = tempfile::tempdir().unwrap();
    let path = root.path().join("authority.sqlite3");
    let mut repo = AuthorityRepository::create_project(&path, &project()).unwrap();
    let old = repo.create_change_observed(&project(), command("old"), input(), "main".into(), "a".repeat(40)).unwrap();
    let plan = crate::authority::FileRestoration {
        path: "art/source.bin".into(),
        commit: "a".repeat(40),
        target: "b".repeat(40),
        oid: "c".repeat(64),
    };
    let mut request = input();
    request.restoration = Some(plan.clone());
    let created = repo.create_change_observed(&project(), command("recover"), request.clone(), "main".into(), plan.target.clone()).unwrap();
    drop(repo);
    let mut repo = AuthorityRepository::open(&path).unwrap();
    let loaded = repo.change(&project(), &created.id).unwrap();
    assert_eq!(loaded.observation.unwrap().restoration, Some(plan.clone()));
    assert_eq!(repo.change(&project(), &old.id).unwrap().observation.unwrap().restoration, None);
    assert_eq!(repo.creation_command_receipt(&project(), &command("recover")).unwrap(), Some(created.clone()));
    assert_eq!(repo.create_change_observed(&project(), command("recover"), request.clone(), "main".into(), plan.target.clone()).unwrap(), created);
    request.restoration.as_mut().unwrap().oid = "d".repeat(64);
    assert!(matches!(repo.create_change_observed(&project(), command("recover"), request, "main".into(), plan.target), Err(AuthorityError::CommandPayloadMismatch(_))));
}
