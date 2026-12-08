#![cfg(test)]
use super::*;

fn create(store: &mut AuthorityStore) -> ChangeRecord {
    store
        .create_change_with_description(
            &project(),
            CommandId::from("create".to_string()),
            "Time".into(),
            "Description".into(),
            vec![],
            vec![],
            vec![],
            None,
        )
        .unwrap()
}

fn times(change: &ChangeRecord) -> (Option<u64>, Option<u64>) {
    (change.created_at_ms, change.stage_entered_at_ms)
}

fn advance(
    store: &mut AuthorityStore,
    change: &ChangeRecord,
    command: &str,
    stage: Stage,
    owner: TransitionOwner,
) -> ChangeRecord {
    store
        .transition(
            &project(),
            &change.id,
            CommandId::from(command.to_string()),
            change.revision,
            stage,
            owner,
        )
        .unwrap()
}

#[test]
fn creation_and_replay_preserve_first_creation() {
    let mut store = AuthorityStore::default();
    store.clock_ms = Some(100);
    let draft = create(&mut store);
    assert_eq!(times(&draft), (Some(100), Some(100)));
    assert_eq!(draft.stage_entry_times, [("Draft".into(), 100)].into());
    store.clock_ms = Some(200);
    assert_eq!(create(&mut store), draft);
    let edited = store
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit-before-recreate".to_string()),
            draft.revision,
            "Revised title".into(),
            "Revised description".into(),
            vec![],
            vec![],
            vec![],
            None,
        )
        .unwrap();
    let separate = store
        .create_change_with_description(
            &project(),
            CommandId::from("second-command".to_string()),
            "Time".into(),
            "Description".into(),
            vec![],
            vec![],
            vec![],
            None,
        )
        .unwrap();
    assert_ne!(separate.id, edited.id);
    assert_ne!(separate.id, draft.id);
    assert_eq!(times(&separate), (Some(200), Some(200)));
    let cancelled = store.delete_change(&project(), &draft.id).unwrap();
    assert_eq!(times(&cancelled), (Some(100), Some(200)));
}

#[test]
fn real_execution_ready_rework_done_and_replays_use_transition_time() {
    let mut store = AuthorityStore::default();
    store.clock_ms = Some(10);
    let draft = create(&mut store);
    let begin = |store: &mut AuthorityStore| {
        store
            .begin_running_with_basis(
                &project(),
                &draft.id,
                CommandId::from("begin".to_string()),
                draft.revision,
                AttemptId::from("attempt".to_string()),
                draft.workspace.id.clone().unwrap(),
                "main".into(),
                "head".into(),
                "semantic".into(),
                vec![],
            )
            .unwrap()
    };
    store.clock_ms = Some(20);
    let running = begin(&mut store);
    assert_eq!(times(&running), (Some(10), Some(20)));
    store.clock_ms = Some(30);
    assert_eq!(begin(&mut store), running);
    let ready = store
        .form_ready_with_review_fixture(
            &project(),
            &running.id,
            CommandId::from("ready".to_string()),
            running.revision,
            AttemptId::from("attempt".to_string()),
            "candidate".into(),
        )
        .unwrap();
    assert_eq!(times(&ready), (Some(10), Some(30)));
    store.clock_ms = Some(40);
    assert_eq!(
        store
            .form_ready_with_review_fixture(
                &project(),
                &running.id,
                CommandId::from("ready".to_string()),
                running.revision,
                AttemptId::from("attempt".to_string()),
                "candidate".into()
            )
            .unwrap(),
        ready
    );
    let rework = advance(
        &mut store,
        &ready,
        "rework",
        Stage::Running,
        TransitionOwner::W1,
    );
    assert_eq!(times(&rework), (Some(10), Some(40)));
    store.clock_ms = Some(50);
    let second_ready = advance(
        &mut store,
        &rework,
        "ready-again",
        Stage::Ready,
        TransitionOwner::R1,
    );
    assert_eq!(times(&second_ready), (Some(10), Some(50)));
    store.clock_ms = Some(60);
    let done = advance(
        &mut store,
        &second_ready,
        "done",
        Stage::Done,
        TransitionOwner::A1,
    );
    assert_eq!(times(&done), (Some(10), Some(60)));
    assert_eq!(
        done.stage_entry_times,
        [
            ("Draft".into(), 10),
            ("Running".into(), 40),
            ("Ready".into(), 50),
            ("Done".into(), 60)
        ]
        .into()
    );
    store.clock_ms = Some(70);
    assert_eq!(
        advance(
            &mut store,
            &second_ready,
            "done",
            Stage::Done,
            TransitionOwner::A1
        ),
        done
    );
}

#[test]
fn failed_commands_definition_stop_resume_and_same_stage_leave_time_unchanged() {
    let mut store = AuthorityStore::default();
    store.clock_ms = Some(100);
    let draft = create(&mut store);
    store.clock_ms = Some(200);
    let before = serde_json::to_value(&store).unwrap();
    assert!(
        store
            .transition(
                &project(),
                &draft.id,
                CommandId::from("bad-owner".to_string()),
                draft.revision,
                Stage::Running,
                TransitionOwner::A1
            )
            .is_err()
    );
    assert!(
        store
            .transition(
                &project(),
                &draft.id,
                CommandId::from("same".to_string()),
                draft.revision,
                Stage::Draft,
                TransitionOwner::C1
            )
            .is_err()
    );
    assert_eq!(serde_json::to_value(&store).unwrap(), before);
    let edited = store
        .update_change_draft(
            &project(),
            &draft.id,
            CommandId::from("edit".to_string()),
            draft.revision,
            "Edited".into(),
            "Edited description".into(),
            vec![],
            vec![],
            vec![],
            None,
        )
        .unwrap();
    assert_eq!(times(&edited), times(&draft));
    let defined = store
        .record_definition(
            &project(),
            &draft.id,
            CommandId::from("definition".to_string()),
            edited.revision,
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            definition_documents(),
            vec![],
            vec![],
        )
        .unwrap();
    assert_eq!(times(&defined), times(&draft));
    let running = store
        .begin_running_with_basis(
            &project(),
            &defined.id,
            CommandId::from("run".to_string()),
            defined.revision,
            AttemptId::from("attempt".to_string()),
            defined.workspace.id.clone().unwrap(),
            "main".into(),
            "head".into(),
            "fingerprint".into(),
            vec![],
        )
        .unwrap();
    store.clock_ms = Some(300);
    let stopped = store
        .stop_change(
            &project(),
            &running.id,
            CommandId::from("stop".to_string()),
            running.revision,
        )
        .unwrap();
    assert_eq!(times(&stopped), times(&running));
    let resumed = store
        .resume_change(
            &project(),
            &stopped.id,
            CommandId::from("resume".to_string()),
            stopped.revision,
        )
        .unwrap();
    assert_eq!(times(&resumed), times(&running));
    let mut same = resumed.clone();
    same.enter_stage(Stage::Running, 999);
    assert_eq!(same, resumed);
    let before_failure = store.changes.get(&running.id).unwrap().clone();
    assert!(
        store
            .form_ready_with_review_fixture(
                &project(),
                &running.id,
                CommandId::from("wrong-attempt".to_string()),
                resumed.revision,
                AttemptId::from("wrong".to_string()),
                "candidate".into()
            )
            .is_err()
    );
    assert!(store.remove_change(&project(), &running.id).is_err());
    assert_eq!(store.changes.get(&running.id).unwrap(), &before_failure);
}

#[test]
fn restart_and_legacy_unknown_preserve_facts_until_real_transition() {
    let mut store = AuthorityStore::default();
    store.clock_ms = Some(100);
    let draft = create(&mut store);
    store.clock_ms = Some(200);
    let running = advance(
        &mut store,
        &draft,
        "run",
        Stage::Running,
        TransitionOwner::C1,
    );
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("authority.json");
    store.persist(&path).unwrap();
    let recovered = AuthorityStore::load(&path).unwrap();
    assert_eq!(
        recovered.changes.get(&draft.id).unwrap().stage_entry_times,
        running.stage_entry_times
    );
    assert_eq!(
        times(&recovered.changes.get(&draft.id).unwrap()),
        times(&running)
    );
    assert_eq!(
        recovered.changes.get(&draft.id).unwrap().execution_state,
        ExecutionState::Idle
    );
    let mut legacy = serde_json::to_value(&store).unwrap();
    fn strip(value: &mut serde_json::Value) {
        match value {
            serde_json::Value::Object(map) => {
                map.remove("createdAtMs");
                map.remove("stageEnteredAtMs");
                map.remove("stageEntryTimes");
                for child in map.values_mut() {
                    strip(child);
                }
            }
            serde_json::Value::Array(items) => {
                for child in items {
                    strip(child);
                }
            }
            _ => {}
        }
    }
    strip(&mut legacy);
    std::fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
    let mut legacy_store = AuthorityStore::load(&path).unwrap();
    let unknown = legacy_store.changes.get(&draft.id).unwrap().clone();
    assert_eq!(times(&unknown), (None, None));
    assert!(unknown.stage_entry_times.is_empty());
    legacy_store.clock_ms = Some(400);
    let ready = advance(
        &mut legacy_store,
        &unknown,
        "legacy-ready",
        Stage::Ready,
        TransitionOwner::R1,
    );
    assert_eq!(times(&ready), (None, Some(400)));
    assert_eq!(ready.stage_entry_times, [("Ready".into(), 400)].into());
    legacy_store.persist(&path).unwrap();
    assert_eq!(
        times(
            &AuthorityStore::load(&path)
                .unwrap()
                .changes
                .get(&draft.id)
                .unwrap()
        ),
        times(&ready)
    );
}
