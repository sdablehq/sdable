#![cfg(test)]
use super::*;
use crate::session::history::tests::{event, fixture};

fn sample() -> (tempfile::TempDir, ProjectId, SessionId, Connection) {
    let tuple = fixture();
    tuple
        .3
        .execute(
            "UPDATE sessions SET intent_trigger=?1",
            [serde_json::to_string(&AgentTrigger::ChangesNewSession).unwrap()],
        )
        .unwrap();
    storage::apply(
        &tuple.3,
        &HistoryEdit::Publish {
            session: tuple.2.clone(),
            entry: Box::new(event("first", "配色以后可以开放给第三方，今天不做。")),
            streaming: false,
        },
    )
    .unwrap();
    tuple
}

fn mutate(db: &Connection, s: &SessionId, id: &str, action: Value) -> Result<(), SessionError> {
    let tx = db.unchecked_transaction().unwrap();
    apply(
        &tx,
        &Edit {
            session: Some(s.clone()),
            id: id.into(),
            writer: IdeaWriter::Human,
            action: serde_json::from_value(action).unwrap(),
        },
    )?;
    tx.commit().unwrap();
    Ok(())
}

fn snapshot(db: &Connection, s: &SessionId) -> Value {
    read::query(
        db,
        IdeaQuery::Library {
            session: Some(s.clone()),
            agent: false,
            search: String::new(),
        },
    )
    .unwrap()
}

fn capture() -> Value {
    json!({"kind":"capture","points":[{"body":"第三方配色暂缓","sources":[{"event":"first","revision":0,"quote":"今天不做"}]}]})
}

#[test]
fn independent_point_keeps_source_and_cannot_be_resurrected_by_replay() {
    let (_t, _p, s, db) = sample();
    let mut bad = capture();
    bad["points"][0]["sources"][0]["quote"] = json!("立即开放");
    assert!(mutate(&db, &s, "first", bad).is_err());
    mutate(&db, &s, "first", capture()).unwrap();
    mutate(&db, &s, "retry", capture()).unwrap();
    let data = snapshot(&db, &s);
    assert_eq!(data["points"].as_array().unwrap().len(), 1);
    assert_eq!(data["points"][0]["sources"][0]["speaker"], "user");
    let id = &data["discrete"][0];
    mutate(
        &db,
        &s,
        "edit",
        json!({"kind":"correct","point":id,"revision":1,"body":"允许以后再讨论配色"}),
    )
    .unwrap();
    assert!(
        mutate(
            &db,
            &s,
            "stale",
            json!({"kind":"delete","point":id,"revision":1})
        )
        .is_err()
    );
    mutate(
        &db,
        &s,
        "delete",
        json!({"kind":"delete","point":id,"revision":2}),
    )
    .unwrap();
    mutate(&db, &s, "first", capture()).unwrap();
    assert_eq!(snapshot(&db, &s)["points"], json!([]));
}

#[test]
fn multiple_topics_revise_detach_and_hide_changed_sources() {
    let (_t, _p, s, db) = sample();
    mutate(&db, &s, "a", capture()).unwrap();
    let p = snapshot(&db, &s)["discrete"][0].clone();
    for name in ["颜色", "插件"] {
        mutate(
            &db,
            &s,
            name,
            json!({"kind":"topic","title":name,"summary":"","members":[p]}),
        )
        .unwrap();
    }
    let old = snapshot(&db, &s);
    assert_eq!(old["discrete"], json!([]));
    let id = &old["topics"][0]["id"];
    mutate(
        &db,
        &s,
        "revise",
        json!({"kind":"revise","topic":id,"revision":1,"title":"外部扩展","summary":"仍在讨论"}),
    )
    .unwrap();
    assert_eq!(snapshot(&db, &s)["topics"][0]["prior"][0]["title"], "插件");
    mutate(
        &db,
        &s,
        "detach",
        json!({"kind":"membership","topic":id,"members":[p],"linked":false}),
    )
    .unwrap();
    assert_eq!(
        snapshot(&db, &s)["points"][0]["topics"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    db.execute("UPDATE session_history SET revision=revision+1", [])
        .unwrap();
    assert_eq!(snapshot(&db, &s)["points"], json!([]));
    assert_eq!(snapshot(&db, &s)["topics"].as_array().unwrap().len(), 1);
    let mut next = capture();
    next["points"][0]["sources"][0]["revision"] = json!(1);
    mutate(&db, &s, "recreated", next).unwrap();
    assert_eq!(snapshot(&db, &s)["points"].as_array().unwrap().len(), 1);
}

fn publish(db: &Connection, s: &SessionId, id: &str, text: &str) {
    storage::apply(
        db,
        &HistoryEdit::Publish {
            session: s.clone(),
            entry: Box::new(event(id, text)),
            streaming: false,
        },
    )
    .unwrap();
}

#[test]
fn oversized_and_failed_messages_do_not_block_later_capture_or_review() {
    let (_t, _p, s, db) = sample();
    db.execute("INSERT INTO idea_queue_state VALUES(1,'v',1)", [])
        .unwrap();
    publish(&db, &s, "big", &"想".repeat(50000));
    publish(&db, &s, "short", "保留离散的想法");
    let batch = |review| {
        read::query(
            &db,
            IdeaQuery::Batch {
                session: s.clone(),
                review,
            },
        )
        .unwrap()
    };
    let data = batch(false);
    assert_eq!(data["covered"], json!([["big", 0]]));
    assert!(data["next"].is_number());
    let update = |action| {
        apply(
            &db,
            &Edit {
                session: Some(s.clone()),
                writer: IdeaWriter::Observer,
                id: "test".into(),
                action,
            },
        )
        .unwrap()
    };
    update(IdeaAction::Settle {
        generation: "v".into(),
        events: vec![("big".into(), 0)],
        failed: true,
    });
    assert_eq!(batch(false)["covered"], json!([["short", 0]]));
    update(IdeaAction::Settle {
        generation: "v".into(),
        events: vec![("short".into(), 0)],
        failed: false,
    });
    publish(&db, &s, "third", "它可以再被复用");
    assert_eq!(batch(false)["background"][0]["text"], "保留离散的想法");
    apply(
        &db,
        &Edit {
            session: Some(s.clone()),
            writer: IdeaWriter::Human,
            id: "retry".into(),
            action: IdeaAction::Retry,
        },
    )
    .unwrap();
    update(IdeaAction::Settle {
        generation: "v".into(),
        events: vec![("big".into(), 0)],
        failed: false,
    });
    assert_eq!(batch(true)["messages"][0]["readOriginal"], true);
    assert!(batch(true).to_string().len() < 1000);
    db.execute("DELETE FROM session_history WHERE event_id='big'", [])
        .unwrap();
    assert_eq!(batch(true)["covered"], json!([["short", 0]]));
    assert_eq!(
        db.query_row("SELECT count(*) FROM idea_batches", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        2
    );
}

#[test]
fn mixed_topic_is_private_and_stale_group_proposal_is_rejected() {
    let (_t, _p, s, db) = sample();
    db.execute("INSERT INTO sessions(id,session_space,adapter,status,revision,intent_trigger) SELECT 'other',session_space,adapter,status,0,intent_trigger FROM sessions LIMIT 1",[]).unwrap();
    let other = SessionId::from("other".to_string());
    publish(&db, &other, "first", "今天不做");
    mutate(&db, &s, "here", capture()).unwrap();
    mutate(&db, &other, "there", capture()).unwrap();
    let a = snapshot(&db, &s);
    let b = snapshot(&db, &other);
    assert_eq!(a["points"].as_array().unwrap().len(), 1);
    let agent = |search: &str| {
        read::query(
            &db,
            IdeaQuery::Library {
                session: Some(s.clone()),
                agent: true,
                search: search.into(),
            },
        )
        .unwrap()
    };
    let check = Edit {
        session: Some(s.clone()),
        writer: IdeaWriter::Observer,
        id: "guard".into(),
        action: IdeaAction::CheckGrouping {
            snapshot: agent(""),
            generation: String::new(),
        },
    };
    apply(&db, &check).unwrap();
    mutate(&db,&s,"both",json!({"kind":"topic","title":"私有方向","summary":"","members":[a["discrete"][0],b["discrete"][0]]})).unwrap();
    assert_eq!(snapshot(&db, &s)["topics"][0]["title"], "私有方向");
    assert_eq!(agent("私有")["topics"], json!([]));
    assert_eq!(agent("第三方")["points"].as_array().unwrap().len(), 1);
    mutate(
        &db,
        &s,
        "manual",
        json!({"kind":"topic","title":"用户定义","summary":"","members":[a["discrete"][0]]}),
    )
    .unwrap();
    assert!(apply(&db, &check).is_err());
}

#[test]
fn synchronizing_queue_only_changes_pending_work_and_never_replays_history() {
    let (_t, _p, session, db) = sample();
    mutate(&db, &session, "saved", capture()).unwrap();
    let saved = snapshot(&db, &session)["points"].clone();
    let count = || {
        db.query_row("SELECT count(*) FROM idea_batches", [], |r| {
            r.get::<_, i64>(0)
        })
        .unwrap()
    };
    let sync = |generation: &str| {
        apply(
            &db,
            &Edit {
                session: None,
                writer: IdeaWriter::Human,
                id: "sync".into(),
                action: IdeaAction::SyncQueue(IdeaQueueState {
                    generation: generation.into(),
                    needs_review: !generation.is_empty(),
                }),
            },
        )
        .unwrap()
    };
    publish(&db, &session, "original", "过去的消息");
    assert_eq!(count(), 0);
    sync("first");
    publish(&db, &session, "new", "新的消息");
    assert_eq!(count(), 1);
    sync("second");
    assert_eq!(count(), 0);
    publish(&db, &session, "later", "再讨论一次");
    assert_eq!(count(), 1);
    sync("");
    publish(&db, &session, "disabled", "关闭之后");
    assert_eq!(count(), 0);
    assert_eq!(snapshot(&db, &session)["points"], saved);
}
