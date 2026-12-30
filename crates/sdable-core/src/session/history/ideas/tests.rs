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
    let counts = || read::query(&db, IdeaQuery::IdeaCounts).unwrap();
    assert_eq!(counts()[s.as_str()], json!({"points":1,"topics":2}));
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
    assert_eq!(counts()[s.as_str()], json!({"points":1,"topics":1}));
    db.execute("UPDATE session_history SET revision=revision+1", [])
        .unwrap();
    assert_eq!(snapshot(&db, &s)["points"], json!([]));
    assert_eq!(counts(), json!({}));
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

#[test]
fn nested_capture_preserves_sources_and_respects_manual_overrides() {
    let (_t, _p, s, db) = sample();
    let run = |id: &str, writer, action: Value| {
        let tx = db.unchecked_transaction().unwrap();
        apply(
            &tx,
            &Edit {
                session: Some(s.clone()),
                writer,
                id: id.into(),
                action: serde_json::from_value(action).unwrap(),
            },
        )?;
        tx.commit().unwrap();
        Ok::<_, SessionError>(())
    };
    let mut root = capture();
    root["points"][0]["sources"][0]["quote"] = json!("配色");
    let mut child = capture()["points"][0].clone();
    child["body"] = json!("今天先不做");
    root["points"][0]["children"] = json!([child]);
    run("tree", IdeaWriter::Observer, root.clone()).unwrap();
    run("same", IdeaWriter::Agent, root).unwrap();
    let data = snapshot(&db, &s);
    let items = data["points"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let a = &items[1]["id"];
    let b = &items[0]["id"];
    assert_eq!(&items[0]["parent"], a);
    let parent = |id: &Value, rev: i64, to: Value| json!({"kind":"reparent","point":id,"revision":rev,"parent":to});
    assert!(run("cycle", IdeaWriter::Agent, parent(a, 1, b.clone())).is_err());
    assert!(run("self", IdeaWriter::Agent, parent(b, 1, b.clone())).is_err());
    run("detach", IdeaWriter::Human, parent(b, 1, Value::Null)).unwrap();
    assert!(run("attach", IdeaWriter::Agent, parent(b, 2, a.clone())).is_err());
    let fix = |rev| json!({"kind":"correct","point":b,"revision":rev,"body":"延期"});
    assert!(run("stale", IdeaWriter::Agent, fix(1)).is_err());
    run("fix", IdeaWriter::Agent, fix(2)).unwrap();
    run("manual", IdeaWriter::Human, fix(3)).unwrap();
    assert!(run("overwrite", IdeaWriter::Agent, fix(4)).is_err());
    run("restore", IdeaWriter::Human, parent(b, 4, a.clone())).unwrap();
    run(
        "remove",
        IdeaWriter::Human,
        json!({"kind":"delete","point":a,"revision":1}),
    )
    .unwrap();
    let data = snapshot(&db, &s);
    assert_eq!(data["points"][0]["parent"], Value::Null);
    assert_eq!(data["points"][0]["prior"], json!(["今天先不做", "延期"]));
}

fn round_trip_v22(db: &mut Connection, project: &ProjectId) {
    use crate::project_storage::upgrade;
    let layout = include_str!("../../../project_storage/database/upgrade/ideas.sql");
    let start = layout.find("CREATE TABLE idea_sources").unwrap();
    let end = layout[start..].find(';').unwrap() + start;
    db.execute_batch(
        "CREATE TEMP TABLE sources AS SELECT * FROM idea_sources;
        DROP TABLE idea_sources;",
    )
    .unwrap();
    db.execute_batch(&layout[start..=end]).unwrap();
    db.execute_batch("INSERT INTO idea_sources
        SELECT s.point,s.ordinal,s.event,s.revision,
          CASE WHEN s.event='reply' THEN '方案二' WHEN p.body='另一条' THEN '配色' ELSE '今天不做' END,
          s.speaker FROM sources s JOIN idea_points p ON s.point=p.id;
        DROP TABLE sources; DROP TABLE idea_threads; DROP TABLE idea_exclusions; PRAGMA user_version=22;").unwrap();
    for step in [22, 23, 23] {
        upgrade::migrate(db, project, upgrade::step_from(step).unwrap()).unwrap();
    }
    assert!(db.prepare("SELECT quote FROM idea_sources").is_err());
}

#[test]
fn only_people_can_write_direct_notes_and_keep_them_between_turns() {
    let (_t, _project, s, db) = sample();
    let note = json!({"kind":"capture","points":[{"body":"一个新想法","sources":[]}]});
    for writer in [IdeaWriter::Agent, IdeaWriter::Observer] {
        let tx = db.unchecked_transaction().unwrap();
        assert!(
            apply(
                &tx,
                &Edit {
                    session: Some(s.clone()),
                    writer,
                    id: "denied".into(),
                    action: serde_json::from_value(note.clone()).unwrap()
                }
            )
            .is_err()
        );
    }
    mutate(&db, &s, "initial", capture()).unwrap();
    let first = snapshot(&db, &s)["points"][0].clone();
    assert!(first["sources"][0].get("quote").is_none());
    mutate(
        &db,
        &s,
        "topic",
        json!({"kind":"topic","title":"方向","summary":"","members":[first["id"]]}),
    )
    .unwrap();
    let topic = snapshot(&db, &s)["topics"][0]["id"].clone();
    let mut grouped = note.clone();
    grouped["points"][0]["topics"] = json!([topic]);
    mutate(&db, &s, "note", grouped).unwrap();
    let point = snapshot(&db, &s)["points"][0].clone();
    assert_eq!(point["sources"], json!([]));
    assert_eq!(point["topics"], json!([topic]));
    assert_eq!(point["manualBody"], true);
    mutate(
        &db,
        &s,
        "attach",
        json!({"kind":"reparent","point":point["id"],"parent":first["id"],"revision":1}),
    )
    .unwrap();
    publish(&db, &s, "next", "后来我认为应该尝试");
    let mut next = capture();
    next["points"][0]["sources"] = json!([{"event":"next","revision":0,"quote":"尝试"}]);
    next["points"][0]["parent"] = point["id"].clone();
    mutate(&db, &s, "later", next).unwrap();
    assert_eq!(snapshot(&db, &s)["points"][0]["parent"], point["id"]);
}

#[test]
fn layout_22_keeps_old_links_and_body_locks_without_guessing_a_parent() {
    let (_t, project, s, mut db) = sample();
    mutate(&db, &s, "one", capture()).unwrap();
    let mut second = capture();
    second["points"][0]["body"] = json!("另一条");
    second["points"][0]["sources"][0]["quote"] = json!("配色");
    mutate(&db, &s, "two", second).unwrap();
    let list = snapshot(&db, &s);
    let ids = &list["discrete"];
    mutate(
        &db,
        &s,
        "link",
        json!({"kind":"link","point":ids[0],"other":ids[1],"linked":true}),
    )
    .unwrap();
    let before = snapshot(&db, &s);
    round_trip_v22(&mut db, &project);
    assert_eq!(snapshot(&db, &s)["points"][0]["related"], json!([ids[1]]));
    assert_eq!(snapshot(&db, &s)["points"][0]["manualBody"], true);
    assert_eq!(snapshot(&db, &s)["points"][0]["parent"], Value::Null);
    assert_eq!(snapshot(&db, &s)["points"], before["points"]);
    let attach = |point: &Value, parent: &Value| json!({"kind":"reparent","point":point,"revision":1,"parent":parent});
    assert!(mutate(&db, &s, "reverse", attach(&ids[0], &ids[1])).is_err());
    mutate(&db, &s, "ordered", attach(&ids[1], &ids[0])).unwrap();
}

#[test]
fn layout_22_measures_the_first_quote_in_visible_assistant_parts() {
    let (_t, project, s, mut db) = sample();
    let mut reply = event("reply", "旧的回退正文");
    reply.event.kind = SessionEventKind::AssistantMessage;
    reply.event.source = None;
    reply.event.parts = serde_json::from_value(json!([
        {"id":"p1","kind":"text","text":"方案一"},
        {"id":"hidden","kind":"reasoning","text":"跳过"},
        {"id":"p2","kind":"text","text":"方案二"}
    ]))
    .unwrap();
    storage::apply(
        &db,
        &HistoryEdit::Publish {
            session: s.clone(),
            entry: Box::new(reply),
            streaming: false,
        },
    )
    .unwrap();
    let mut item = capture();
    item["points"][0]["sources"] = json!([{"event":"reply","revision":0,"quote":"方案二"}]);
    mutate(&db, &s, "assistant", item).unwrap();
    round_trip_v22(&mut db, &project);
    assert_eq!(snapshot(&db, &s)["points"][0]["offset"], "方案一\n".len());
}

#[test]
fn automatic_capture_cannot_attribute_two_speakers_to_one_point() {
    let (_t, _p, s, db) = sample();
    let mut reply = event("reply", "先试一种配色");
    reply.event.kind = SessionEventKind::AssistantMessage;
    reply.event.source = None;
    storage::apply(
        &db,
        &HistoryEdit::Publish {
            session: s.clone(),
            entry: Box::new(reply),
            streaming: false,
        },
    )
    .unwrap();
    let mut action = capture();
    action["points"][0]["sources"]
        .as_array_mut()
        .unwrap()
        .push(json!({"event":"reply","revision":0,"quote":"先试"}));
    let tx = db.unchecked_transaction().unwrap();
    let edit = Edit {
        session: Some(s),
        writer: IdeaWriter::Agent,
        id: "mixed".into(),
        action: serde_json::from_value(action).unwrap(),
    };
    assert!(apply(&tx, &edit).is_err());
}

#[test]
fn manually_captured_continuations_cannot_be_silently_detached() {
    let (_t, _p, s, db) = sample();
    let mut tree = capture();
    tree["points"][0]["sources"][0]["quote"] = json!("配色");
    tree["points"][0]["children"] = capture()["points"].clone();
    mutate(&db, &s, "tree", tree).unwrap();
    let data = snapshot(&db, &s);
    assert_eq!(data["points"][1]["manualParent"], false);
    let child = &data["points"][0];
    assert_eq!(child["manualParent"], true);
    let tx = db.unchecked_transaction().unwrap();
    let edit = Edit {
        session: Some(s),
        writer: IdeaWriter::Agent,
        id: "detach".into(),
        action: IdeaAction::Reparent {
            point: child["id"].as_str().unwrap().into(),
            revision: 1,
            parent: None,
        },
    };
    assert!(apply(&tx, &edit).is_err());
}

#[test]
fn detached_topic_members_stay_detached_until_readded_by_a_person() {
    let (_t, _p, s, db) = sample();
    mutate(&db, &s, "one", capture()).unwrap();
    let point = snapshot(&db, &s)["discrete"][0].clone();
    mutate(
        &db,
        &s,
        "group",
        json!({"kind":"topic","title":"配色","summary":"","members":[point]}),
    )
    .unwrap();
    let topic = snapshot(&db, &s)["topics"][0]["id"].clone();
    let membership =
        |linked| json!({"kind":"membership","topic":topic,"members":[point],"linked":linked});
    mutate(&db, &s, "detach", membership(false)).unwrap();
    for writer in [IdeaWriter::Observer, IdeaWriter::Agent] {
        let tx = db.unchecked_transaction().unwrap();
        assert!(
            apply(
                &tx,
                &Edit {
                    session: Some(s.clone()),
                    writer,
                    id: "auto".into(),
                    action: serde_json::from_value(membership(true)).unwrap()
                }
            )
            .is_err()
        );
    }
    mutate(&db, &s, "restore", membership(true)).unwrap();
    assert_eq!(snapshot(&db, &s)["points"][0]["topics"], json!([topic]));
}
