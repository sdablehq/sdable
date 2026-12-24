#![cfg(test)]
use super::*;
mod catalog;
mod dispatch;
mod experiments;
use crate::session::SessionReadScope;
use crate::session::history::tests::{event, fixture};
use ExplorationAction::*;

fn publish(db: &Connection, s: &SessionId, id: &str, body: &str) {
    storage::apply(
        db,
        &HistoryEdit::Publish {
            session: s.clone(),
            entry: Box::new(event(id, body)),
            streaming: false,
        },
    )
    .unwrap()
}
fn change(
    db: &Connection,
    p: &ProjectId,
    source: &SessionId,
    key: &str,
    action: ExplorationAction,
    agent: bool,
) -> Result<SessionId, SessionError> {
    let tx = db.unchecked_transaction().unwrap();
    let before = SessionStore::read_project_scope(
        std::path::Path::new(db.path().unwrap()),
        p,
        &SessionReadScope::Admission {
            requester: Some(source.clone()),
            command: format!("explore:{key}"),
        },
    )?;
    let mut next = before.clone();
    let result = next.stage_exploration(p, Some(source.clone()), key, agent, action)?;
    next.persist_project_delta_in(&tx, p, &before)?;
    tx.commit().unwrap();
    Ok(result.into())
}
fn setup() -> (tempfile::TempDir, ProjectId, SessionId, Connection) {
    let fixture = fixture();
    fixture
        .3
        .execute(
            "UPDATE sessions SET intent_trigger=?1",
            [serde_json::to_string(&AgentTrigger::ChangesNewSession).unwrap()],
        )
        .unwrap();
    fixture
}
fn create(title: &str, profile: Option<String>) -> ExplorationAction {
    Create {
        title: title.into(),
        profile,
        attach: false,
        idea: Some("待试用".into()),
    }
}

#[test]
fn dispatch_keeps_the_space_and_model_without_forking_history() {
    let (_temp, project, first, db) = setup();
    publish(&db, &first, "a", "不可继承的旧对话");
    let main = change(&db, &project, &first, "create", create("布局", None), true).unwrap();
    publish(&db, &main, "b", "主会话内容");
    let dispatch = Continue {
        space: main.as_str().into(),
        title: "修改布局".into(),
        fresh: true,
    };
    assert!(change(&db, &project, &first, "foreign", dispatch.clone(), false).is_err());
    assert!(change(&db, &project, &main, "agent", dispatch.clone(), true).is_err());
    let child = change(&db, &project, &main, "batch", dispatch.clone(), false).unwrap();
    assert_eq!(
        child,
        change(&db, &project, &main, "batch", dispatch, false).unwrap()
    );
    assert_ne!(child, main);
    let detail = memory::prepare(&db, &child, true).unwrap().unwrap();
    assert_eq!(
        detail.profile,
        memory::prepare(&db, &main, true).unwrap().unwrap().profile
    );
    assert_eq!(detail.context["space"], main.as_str());
    assert_eq!(detail.context["inherited"]["messageCount"], 0);
    assert_eq!(detail.context["otherSessions"], json!([]));
    let session = storage::read(&db, &child, None, 20).unwrap();
    assert!(session.entries.is_empty() && session.provider_session_id.is_none());
    let data = read::query(
        &db,
        ExplorationQuery::Space {
            space: main.as_str().into(),
        },
    )
    .unwrap();
    let row = data["sessions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == child.as_str())
        .unwrap();
    assert_eq!(row["dispatchOrigin"], main.as_str());
    assert!(row["source"].is_null());
    let branch: ExplorationAction =
        serde_json::from_value(json!({"kind":"continue","space":main.as_str(),"title":"普通分叉"}))
            .unwrap();
    assert!(
        serde_json::to_value(&branch)
            .unwrap()
            .get("fresh")
            .is_none()
    );
    let fork = change(&db, &project, &main, "fork", branch, false).unwrap();
    assert_eq!(
        memory::prepare(&db, &fork, true).unwrap().unwrap().context["inherited"]["messageCount"],
        2
    );
}

#[test]
fn versioned_fork_across_replacement_backfill_restart_and_nested_fork() {
    let (temp, p, a, db) = setup();
    publish(&db, &a, "first", "第一版");
    publish(&db, &a, "second", "第二条");
    db.execute("INSERT INTO session_history_gaps VALUES(?1)", [a.as_str()])
        .unwrap();
    let b = change(&db, &p, &a, "create", create("工作模型", None), true).unwrap();
    assert_eq!(
        b,
        change(&db, &p, &a, "create", create("工作模型", None), true).unwrap()
    );
    assert!(change(&db, &p, &a, "create", create("other", None), true).is_err());
    let mut corrected = event("first", "更正");
    corrected.event.images[0] = "new".into();
    storage::apply(
        &db,
        &HistoryEdit::Publish {
            session: a.clone(),
            entry: Box::new(corrected),
            streaming: false,
        },
    )
    .unwrap();
    storage::apply(
        &db,
        &HistoryEdit::Recover {
            session: a.clone(),
            entries: vec![event("old", "后补"), event("first", "ignore")],
            more: false,
        },
    )
    .unwrap();
    publish(&db, &a, "139", "不应出现");
    db.execute("DELETE FROM session_history WHERE event_id='second'", [])
        .unwrap();
    publish(&db, &b, "follow", "分支内");
    let c = change(&db, &p, &b, "again", create("另一分支", None), false).unwrap();
    publish(&db, &b, "follow", "新正文");
    db.execute(
        "UPDATE sessions SET status=?2 WHERE id=?1",
        params![
            a.as_str(),
            serde_json::to_string(&SessionStatus::Archived).unwrap()
        ],
    )
    .unwrap();
    drop(db);
    let db =
        crate::project_storage::ProjectDatabase::open(&temp.path().join("project.sqlite3"), &p)
            .unwrap();
    let window = storage::read(&db, &c, None, 2).unwrap();
    assert!(window.gap);
    assert_eq!(window.earlier, 1);
    assert_eq!(window.entries[0].entry.event.content, "第二条");
    assert_eq!(window.entries[1].entry.event.content, "分支内");
    let start = storage::read(&db, &c, Some(1), 2).unwrap();
    assert_eq!(
        start.entries[0].entry.event.images,
        event("", "").event.images
    );
    assert_eq!(start.entries[0].entry.event.content, "第一版");
    assert!(window.provider_session_id.is_none() && window.workspace.is_none());
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM exploration_versions WHERE saved IS NOT NULL",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        3
    );
    let context = memory::prepare(&db, &c, true).unwrap().unwrap();
    assert_eq!(context.context["inherited"]["messageCount"], 3);
    assert!(!context.context.to_string().contains("不应出现"));
    let q = |term: &str| {
        read::query(
            &db,
            ExplorationQuery::Search {
                profile: Some(context.profile.clone()),
                session: None,
                query: term.into(),
                before: None,
            },
        )
        .unwrap()
    };
    assert_eq!(q("第一版")["results"].as_array().unwrap().len(), 1);
    assert_eq!(q("新正文")["results"], json!([]));
    let index = read::query(&db, ExplorationQuery::Index).unwrap();
    assert_eq!(index["spaces"].as_array().unwrap().len(), 2);
    let detail = read::query(
        &db,
        ExplorationQuery::Space {
            space: b.as_str().into(),
        },
    )
    .unwrap();
    assert_eq!(detail["sessions"][0]["inherited"], 2);
    let src = read::query(
        &db,
        ExplorationQuery::Source {
            note: "explore:create".into(),
        },
    )
    .unwrap();
    assert_eq!(src["text"], "第二条");
}

#[test]
fn responsible_profile_assignment_cues_and_consultation_are_separate() {
    let (_temp, p, a, db) = setup();
    publish(&db, &a, "a1", "最早");
    let b = change(&db, &p, &a, "b", create("b", None), false).unwrap();
    let c = change(&db, &p, &a, "c", create("c", None), false).unwrap();
    let profile = active_owner(&db, &b);
    let assign = |id: &SessionId| Assign {
        space: id.as_str().into(),
        profile: profile.clone(),
    };
    change(&db, &p, &a, "assign", assign(&c), false).unwrap();
    assert_eq!(active_owner(&db, &c), profile);
    publish(&db, &c, "c1", "新认识");
    let delivered = memory::prepare(&db, &b, false).unwrap().unwrap();
    assert!(delivered.context.to_string().contains("新认识"));
    publish(&db, &c, "c2", "投递期间");
    change(
        &db,
        &p,
        &b,
        "ack",
        Delivered {
            profile: profile.clone(),
            through: delivered.through.unwrap(),
        },
        false,
    )
    .unwrap();
    let next = memory::prepare(&db, &b, false).unwrap().unwrap();
    assert!(!next.context.to_string().contains("新认识"));
    assert!(next.context.to_string().contains("投递期间"));
    let d = change(&db, &p, &a, "d", create("d", None), false).unwrap();
    publish(&db, &d, "human", "已经确认 B");
    let record = |quote: &str| Record {
        space: d.as_str().into(),
        text: "采用 B".into(),
        category: "agreement".into(),
        quote: Some(quote.into()),
        event: None,
        replaces: None,
    };
    assert!(change(&db, &p, &d, "bad", record("完全错误"), true).is_err());
    change(&db, &p, &d, "good", record("确认 B"), true).unwrap();
    let notes = read::notes(&db, d.as_str(), 8, true).unwrap();
    assert_eq!(notes[0]["category"], "idea");
    assert_eq!(notes[0]["cited"], true);
    db.execute(
        "UPDATE exploration_notes SET kind='agreement' WHERE id=?1",
        [notes[0]["id"].as_str().unwrap()],
    )
    .unwrap();
    let history = read::notes(&db, d.as_str(), 8, true).unwrap();
    assert_eq!(history, notes);
    assert!(change(&db, &p, &a, "late", assign(&d), false).is_err());
    let ask = change(
        &db,
        &p,
        &b,
        "question",
        Ask {
            recipient: d.as_str().into(),
            question: "今天呢？".into(),
        },
        true,
    )
    .unwrap();
    let reply = Reply {
        question: ask.as_str().into(),
        text: "依然采用 B".into(),
    };
    assert!(change(&db, &p, &c, "wrong", reply.clone(), true).is_err());
    change(&db, &p, &d, "reply", reply, true).unwrap();
    let ctx = memory::prepare(&db, &b, false).unwrap().unwrap();
    assert_eq!(ctx.context["consultations"][0]["answer"], "依然采用 B");
    assert!(
        serde_json::from_value::<ExplorationAction>(
            json!({"kind":"delivered","profile":"x","through":32})
        )
        .is_err()
    );
}

fn active_owner(db: &Connection, id: &SessionId) -> String {
    db.query_row(
        "SELECT owner FROM exploration_spaces WHERE id=?1",
        [id.as_str()],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn archived_directions_restore_their_retired_owner_and_remain_searchable() {
    let (_temp, p, a, db) = setup();
    let b = change(&db, &p, &a, "b", create("branch", None), false).unwrap();
    let profile = active_owner(&db, &b);
    publish(&db, &b, "b1", "hello again");
    let mark = |value| Mark {
        space: b.as_str().into(),
        archived: Some(value),
        pinned: None,
        waiting: None,
    };
    let retire = || Retire {
        profile: profile.clone(),
    };
    assert!(change(&db, &p, &a, "early", retire(), false).is_err());
    change(&db, &p, &a, "hide", mark(true), false).unwrap();
    change(&db, &p, &a, "retire", retire(), false).unwrap();
    let result = read::query(
        &db,
        ExplorationQuery::Search {
            profile: Some(profile.clone()),
            session: None,
            before: None,
            query: "AGAIN".into(),
        },
    )
    .unwrap();
    assert_eq!(result["results"][0]["text"], "hello again");
    change(&db, &p, &a, "restore", mark(false), false).unwrap();
    let index = read::query(&db, ExplorationQuery::Index).unwrap();
    assert_eq!(index["profiles"][0]["retired"], false);
    assert_eq!(index["spaces"][0]["archived"], false);
    assert_eq!(index["links"][0]["title"], "branch");
}

#[test]
fn correcting_a_destination_keeps_the_whole_revision_chain_and_original_quote() {
    let (_temp, p, a, db) = setup();
    publish(&db, &a, "a1", "最早的原话");
    let b = change(&db, &p, &a, "b", create("b", None), false).unwrap();
    let c = change(&db, &p, &a, "c", create("c", None), false).unwrap();
    let record = |body: &str, replaces| Record {
        space: b.as_str().into(),
        category: "finding".into(),
        text: body.into(),
        quote: None,
        event: Some("a1".into()),
        replaces,
    };
    let original = change(&db, &p, &a, "first", record("初稿", None), true).unwrap();
    let revised = change(
        &db,
        &p,
        &a,
        "update",
        record("修订", Some(original.as_str().into())),
        false,
    )
    .unwrap();
    let move_note = |id: &SessionId| Relocate {
        note: id.as_str().into(),
        from: b.as_str().into(),
        space: c.as_str().into(),
    };
    assert!(change(&db, &p, &a, "wrong", move_note(&original), false).is_err());
    assert!(change(&db, &p, &a, "agent", move_note(&revised), true).is_err());
    change(&db, &p, &a, "move", move_note(&revised), false).unwrap();
    let notes = read::notes(&db, c.as_str(), 10, false).unwrap();
    assert_eq!(
        notes.iter().filter(|n| n["category"] == "finding").count(),
        2
    );
    let quote = read::query(
        &db,
        ExplorationQuery::Source {
            note: original.as_str().into(),
        },
    )
    .unwrap();
    assert_eq!(quote["text"], "最早的原话");
    assert!(
        !read::notes(&db, b.as_str(), 10, false)
            .unwrap()
            .iter()
            .any(|n| n["category"] == "finding")
    );
}

#[test]
fn consultation_replies_are_bounded_retriable_and_only_delivered_to_the_asking_session() {
    let (_temp, p, seed, db) = setup();
    publish(&db, &seed, "start", "比较两个版本");
    let a = change(&db, &p, &seed, "a", create("提问", None), false).unwrap();
    let profile = active_owner(&db, &a);
    let peer = change(
        &db,
        &p,
        &seed,
        "peer",
        create("同一负责人", Some(profile.clone())),
        false,
    )
    .unwrap();
    let b = change(&db, &p, &seed, "b", create("答复", None), false).unwrap();
    let ask_and_answer = |i| {
        let question = change(
            &db,
            &p,
            &a,
            &format!("ask-{i}"),
            Ask {
                recipient: b.as_str().into(),
                question: format!("问题 {i}"),
            },
            true,
        )
        .unwrap();
        change(
            &db,
            &p,
            &b,
            &format!("reply-{i}"),
            Reply {
                question: question.as_str().into(),
                text: format!("答复 {i}"),
            },
            true,
        )
        .unwrap();
    };
    let read = |id: &SessionId| memory::prepare(&db, id, false).unwrap().unwrap();
    let answers = |batch: &Experience| {
        batch.context["consultations"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q["answer"].as_str().unwrap().to_owned())
            .collect::<Vec<_>>()
    };
    let ack = |request: &str, batch: &Experience| {
        change(
            &db,
            &p,
            &a,
            request,
            Delivered {
                profile: profile.clone(),
                through: batch.through.unwrap(),
            },
            false,
        )
        .unwrap();
    };
    for i in 1..=5 {
        ask_and_answer(i);
    }
    let first = read(&a);
    assert_eq!(answers(&first), ["答复 1", "答复 2", "答复 3", "答复 4"]);
    assert_eq!(answers(&read(&a)), answers(&first));
    assert!(answers(&read(&peer)).is_empty());
    assert!(
        !read(&peer).context["otherSessions"]
            .to_string()
            .contains("答复 1")
    );
    ask_and_answer(6);
    ack("ack-first", &first);
    let next = read(&a);
    assert_eq!(answers(&next), ["答复 5", "答复 6"]);
    ack("ack-second", &next);
    assert!(answers(&read(&a)).is_empty());
    for session in [&a, &b] {
        let detail = read::query(
            &db,
            ExplorationQuery::Space {
                space: session.as_str().into(),
            },
        )
        .unwrap();
        assert_eq!(detail["consultations"].as_array().unwrap().len(), 6);
    }
}
