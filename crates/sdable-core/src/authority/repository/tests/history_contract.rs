#![cfg(test)]
use super::*;
use crate::authority::cleanup::{CleanupKind, CleanupStep};
use crate::change_history::{DraftField, HistoryData, HistoryQuery};

fn history(repo: &AuthorityRepository, change: &ChangeId) -> crate::change_history::HistoryPage {
    repo.change_history(&p(), change, &HistoryQuery::default())
        .unwrap()
}

#[test]
fn write_failures_roll_back_object_receipt_sequence_and_event_after_reopen() {
    for (boundary, trigger) in [
        (
            "object",
            "CREATE TEMP TRIGGER reject_write BEFORE UPDATE ON changes BEGIN SELECT RAISE(ABORT,'object fault'); END;",
        ),
        (
            "receipt",
            "CREATE TEMP TRIGGER reject_write BEFORE INSERT ON authority_command_receipts BEGIN SELECT RAISE(ABORT,'receipt fault'); END;",
        ),
        (
            "sequence",
            "CREATE TEMP TRIGGER reject_write BEFORE UPDATE ON change_history_streams BEGIN SELECT RAISE(ABORT,'sequence fault'); END;",
        ),
        (
            "event",
            "CREATE TEMP TRIGGER reject_write BEFORE INSERT ON change_history_events BEGIN SELECT RAISE(ABORT,'event fault'); END;",
        ),
    ] {
        let (dir, mut repo, draft) = repo();
        let before = history(&repo, &draft.id);
        repo.configure_test_writer(trigger).unwrap();
        assert!(
            repo.update_change_draft(
                &p(),
                &draft.id,
                c("failed-edit"),
                draft.revision,
                "edited".into(),
                "secret body".into(),
                vec![],
                vec![],
                vec![],
                draft.destination_ref.clone(),
            )
            .is_err(),
            "{boundary} fault must reject the complete transaction"
        );
        repo.configure_test_writer("DROP TRIGGER reject_write")
            .unwrap();
        drop(repo);

        let path = dir.path().join("authority.sqlite3");
        let mut reopened = AuthorityRepository::open_project(&path, &p()).unwrap();
        assert_eq!(
            reopened.change(&p(), &draft.id).unwrap(),
            draft,
            "{boundary}"
        );
        let after = history(&reopened, &draft.id);
        assert_eq!(
            after
                .items
                .iter()
                .map(|item| (&item.event_id, item.sequence))
                .collect::<Vec<_>>(),
            before
                .items
                .iter()
                .map(|item| (&item.event_id, item.sequence))
                .collect::<Vec<_>>(),
            "{boundary}"
        );
        let receipt_count: i64 = reopened.db.query_row(
            "SELECT count(*) FROM authority_command_receipts WHERE domain='authority' AND command_id='failed-edit'",
            [], |row| row.get(0),
        ).unwrap();
        assert_eq!(receipt_count, 0, "{boundary}");
        let stream: (i64, i64) = reopened.db.query_row(
            "SELECT history_version,last_sequence FROM change_history_streams WHERE change_id=?1",
            [draft.id.as_str()], |row| Ok((row.get(0)?, row.get(1)?)),
        ).unwrap();
        assert_eq!(
            stream,
            (
                before.history_version as i64,
                before.items.last().unwrap().sequence as i64
            ),
            "{boundary}"
        );
        let edited = reopened
            .update_change_draft(
                &p(),
                &draft.id,
                c("failed-edit"),
                draft.revision,
                "edited".into(),
                "secret body".into(),
                vec![],
                vec![],
                vec![],
                draft.destination_ref.clone(),
            )
            .unwrap();
        assert_eq!(edited.revision, draft.revision + 1, "{boundary}");
        let written = history(&reopened, &draft.id);
        assert_eq!(written.items.len(), before.items.len() + 1, "{boundary}");
        assert_eq!(
            written.items.last().unwrap().sequence,
            before.items.last().unwrap().sequence + 1,
            "{boundary}"
        );
    }
}

#[test]
fn successive_draft_edits_preserve_original_and_explicit_clear_after_reopen() {
    let (dir, mut repo, draft) = repo();
    let first = repo
        .update_change_draft(
            &p(),
            &draft.id,
            c("edit-first"),
            draft.revision,
            "first title".into(),
            "first body".into(),
            vec![],
            vec![],
            vec![],
            draft.destination_ref.clone(),
        )
        .unwrap();
    let second = repo
        .update_change_draft(
            &p(),
            &draft.id,
            c("edit-clear"),
            first.revision,
            "second title".into(),
            String::new(),
            vec![],
            vec![],
            vec![],
            draft.destination_ref.clone(),
        )
        .unwrap();
    assert_eq!(second.description, "");
    drop(repo);

    let reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let page = history(&reopened, &draft.id);
    let edits = page
        .items
        .iter()
        .filter(|item| item.kind == "draftUpdated")
        .collect::<Vec<_>>();
    assert_eq!(edits.len(), 2);
    for (summary, expected_title, expected_body) in [
        (edits[0], "first title", "first body"),
        (edits[1], "second title", ""),
    ] {
        let event = reopened
            .change_history_detail(&p(), &draft.id, &summary.event_id, page.history_version)
            .unwrap();
        let HistoryData::DraftUpdated { fields } = event.data else {
            panic!("expected draft update");
        };
        assert!(fields.contains(&DraftField::Title(expected_title.into())));
        assert!(fields.contains(&DraftField::Description(expected_body.into())));
    }
    assert_eq!(reopened.change(&p(), &draft.id).unwrap().description, "");
}

#[test]
fn repeated_cleanup_failure_values_are_distinct_facts_and_late_callback_is_rejected() {
    let (dir, mut repo, draft) = repo();
    let progress = repo
        .update_change(&p(), &draft.id, &[], &[], |store| {
            store
                .begin_cleanup(&p(), &draft.id, draft.revision, CleanupKind::Delete)
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let key = progress.key();
    for message in ["failure A", "failure B", "failure A"] {
        repo.update_change(&p(), &draft.id, &[], &[], |store| {
            store
                .fail_cleanup(&key, CleanupStep::SessionsStopped, message.into())
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    }
    let before_duplicate = history(&repo, &draft.id);
    repo.update_change(&p(), &draft.id, &[], &[], |store| {
        store
            .fail_cleanup(&key, CleanupStep::SessionsStopped, "failure A".into())
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    let after_duplicate = history(&repo, &draft.id);
    assert_eq!(after_duplicate.items.len(), before_duplicate.items.len());
    repo.update_change(&p(), &draft.id, &[], &[], |store| {
        store
            .acknowledge_cleanup_step(&key, CleanupStep::SessionsStopped)
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    assert!(
        repo.update_change(&p(), &draft.id, &[], &[], |store| store
            .fail_cleanup(&key, CleanupStep::SessionsStopped, "late failure".into())
            .map_err(crate::error::ErrorInput::from))
            .is_err()
    );
    drop(repo);

    let reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let page = history(&reopened, &draft.id);
    let failures = page
        .items
        .iter()
        .filter(|item| item.kind == "cleanupFailed")
        .collect::<Vec<_>>();
    assert_eq!(failures.len(), 4);
    let digests = failures
        .iter()
        .map(|summary| {
            let event = reopened
                .change_history_detail(&p(), &draft.id, &summary.event_id, page.history_version)
                .unwrap();
            let HistoryData::CleanupFailed { failure_digest } = event.data else {
                panic!("expected cleanup failure");
            };
            failure_digest
        })
        .collect::<Vec<_>>();
    assert_eq!(digests[0], digests[2]);
    assert_ne!(digests[0], digests[1]);
    assert_eq!(digests[3], None);
    assert!(
        digests
            .iter()
            .flatten()
            .all(|digest| digest.starts_with("sha256:") && !digest.contains("failure"))
    );
    assert_eq!(
        reopened
            .change_snapshot(&p(), &draft.id)
            .unwrap()
            .cleanup_request(&key)
            .unwrap()
            .failure,
        None
    );
}

#[test]
fn stage_history_uses_transition_time_and_non_stage_updates_do_not_reenter() {
    let (dir, mut repo, draft) = repo();
    repo.update_change(&p(), &draft.id, &[], &[], |store| {
        store.clock_ms = Some(10);
        store
            .set_draft_observation(&p(), &draft.id, "main".into(), "new head".into())
            .map_err(crate::error::ErrorInput::from)
    })
    .unwrap();
    assert_eq!(
        history(&repo, &draft.id)
            .items
            .iter()
            .filter(|item| item.kind == "changeStageChanged")
            .count(),
        0
    );
    let running = repo
        .update_change(&p(), &draft.id, &[c("run")], &[], |store| {
            store.clock_ms = Some(20);
            store
                .begin_running_with_basis(
                    &p(),
                    &draft.id,
                    c("run"),
                    draft.revision,
                    AttemptId::from("a".to_string()),
                    draft.workspace.id.clone().unwrap(),
                    "main".into(),
                    "basis".into(),
                    "catalog".into(),
                    vec![],
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(running.stage_entered_at_ms, Some(20));
    let stopped = repo
        .update_change(&p(), &draft.id, &[c("stop")], &[], |store| {
            store.clock_ms = Some(25);
            store
                .stop_change(&p(), &draft.id, c("stop"), running.revision)
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    let resumed = repo
        .update_change(&p(), &draft.id, &[c("resume")], &[], |store| {
            store.clock_ms = Some(27);
            store
                .resume_change(&p(), &draft.id, c("resume"), stopped.revision)
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(stopped.stage_entered_at_ms, running.stage_entered_at_ms);
    assert_eq!(resumed.stage_entered_at_ms, running.stage_entered_at_ms);
    let ready = repo
        .update_change(&p(), &draft.id, &[c("ready")], &[], |store| {
            store.clock_ms = Some(30);
            store
                .form_ready_with_review_fixture(
                    &p(),
                    &draft.id,
                    c("ready"),
                    resumed.revision,
                    resumed.attempt_id.clone().unwrap(),
                    "candidate".into(),
                )
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(ready.stage_entered_at_ms, Some(30));
    let reworked = repo
        .seed_change_domains_for_test(&p(), &draft.id, &[c("rework")], &[], |store, _work| {
            store.clock_ms = Some(40);
            store
                .commit_rework(&p(), &draft.id, c("rework"), ready.revision)
                .map_err(crate::error::ErrorInput::from)
        })
        .unwrap();
    assert_eq!(reworked.stage_entered_at_ms, Some(40));
    assert_eq!(reworked.execution_state, ExecutionState::Idle);
    drop(repo);

    let reopened =
        AuthorityRepository::open_project(&dir.path().join("authority.sqlite3"), &p()).unwrap();
    let page = history(&reopened, &draft.id);
    let stage_events = page
        .items
        .iter()
        .filter(|item| item.kind == "changeStageChanged")
        .collect::<Vec<_>>();
    assert_eq!(stage_events.len(), 3);
    assert_eq!(
        stage_events
            .iter()
            .map(|item| item.occurred_at_ms)
            .collect::<Vec<_>>(),
        vec![Some(20), Some(30), Some(40)]
    );
    for (summary, from, to) in [
        (stage_events[0], Stage::Draft, Stage::Running),
        (stage_events[1], Stage::Running, Stage::Ready),
        (stage_events[2], Stage::Ready, Stage::Running),
    ] {
        let event = reopened
            .change_history_detail(&p(), &draft.id, &summary.event_id, page.history_version)
            .unwrap();
        assert!(
            matches!(event.data, HistoryData::ChangeStageChanged { from: actual_from, to: actual_to } if actual_from == from && actual_to == to)
        );
    }
    let current = reopened.change(&p(), &draft.id).unwrap();
    assert_eq!(current.stage, Stage::Running);
    assert_eq!(current.stage_entered_at_ms, Some(40));
    assert_eq!(current.stage_entry_times.get("Running"), Some(&40));
}
