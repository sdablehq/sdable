#![cfg(test)]
use super::*;
use crate::project_storage::ProjectDatabase;
use std::path::Path;

#[test]
fn references_do_not_assign_changes_and_direct_experiment_links_are_rejected() {
    let (_temp, p, a, db) = setup();
    let space = change(&db, &p, &a, "create", create("两种排版", None), true).unwrap();
    publish(&db, &space, "user", "比较 A 和 B");
    let x = start(&db, &p, &space, "begin");
    command(&db, &p, &space, "update1", page(&space, &x, 1, "A"), true).unwrap();
    let v1 = extract(&db, &p, &space, &x, 2);
    command(&db, &p, &space, "update2", page(&space, &x, 3, "B"), true).unwrap();
    let v2 = extract(&db, &p, &space, &x, 4);
    for id in ["a", "b"] {
        db.execute(
            "INSERT INTO changes(id,title,description,stage,execution_state,revision,
             stage_entry_times_json,spec_keys_json,principle_keys_json,workspace_id,workspace_state,workspace_revision)
             VALUES (?1,'两种排版','','Ready','idle',1,'{\"Ready\":48}','[]','[]',?1,'planned',0)", [id]
        ).unwrap();
    }
    for v in [v1, v2] {
        db.execute(
            "INSERT INTO exploration_holds(version,owner) VALUES (?1,'definition:a')",
            [v],
        )
        .unwrap();
    }
    let detail = read::query(
        &db,
        ExplorationQuery::Space {
            space: space.as_str().into(),
        },
    )
    .unwrap();
    assert_eq!(detail["changes"], json!([]));
    let catalog = || read::query(&db, ExplorationQuery::Catalog).unwrap();
    let relation = |key: &str, target: &str, linked: bool| {
        command(
            &db,
            &p,
            &space,
            key,
            json!({"kind":"setRelation","change":target,"space":space.as_str(),"linked":linked}),
            true,
        )
    };
    relation("place", "a", true).unwrap();
    assert_eq!(
        catalog()["changeSpaces"],
        json!([{"space":space.as_str(),"change":"a"}])
    );
    relation("exclude", "a", false).unwrap();
    assert_eq!(catalog()["changeSpaces"], json!([]));
    assert_eq!(catalog()["references"].as_array().unwrap().len(), 2);
    relation("include", "b", true).unwrap();
    relation("repeat", "b", true).unwrap();
    assert_eq!(
        catalog()["changeSpaces"],
        json!([{"space":space.as_str(),"change":"b"}])
    );
    let pair = |key: &str, linked: bool| {
        command(
            &db,
            &p,
            &space,
            key,
            json!({"kind":"setRelation","experiment":x,"change":"b","linked":linked}),
            true,
        )
    };
    assert!(pair("link", true).is_err());
    assert!(pair("unlink", false).is_err());
    assert_eq!(catalog()["experimentChanges"], json!([]));
    assert!(command(&db,&p,&space,"too-many",
      json!({"kind":"setRelation","space":space.as_str(),"experiment":x,"change":"b","linked":false}),true).is_err());
    assert_eq!(catalog()["references"].as_array().unwrap().len(), 2);
}

fn command(
    db: &Connection,
    p: &ProjectId,
    s: &SessionId,
    key: &str,
    body: Value,
    agent: bool,
) -> Result<String, SessionError> {
    let action: ExplorationAction = serde_json::from_value(body.clone()).unwrap();
    let json = serde_json::to_value(&action).unwrap();
    assert_eq!(json["kind"], body["kind"]);
    change(db, p, s, key, action, agent).map(|id| id.as_str().to_owned())
}

fn start(db: &Connection, p: &ProjectId, s: &SessionId, key: &str) -> String {
    command(
        db,
        p,
        s,
        key,
        json!({"kind":"startExperiment","space":s.as_str(),"title":"列表密度"}),
        true,
    )
    .unwrap()
}

fn page(s: &SessionId, x: &str, n: i64, name: &str) -> Value {
    json!({"kind":"updateExperiment","space":s.as_str(),"experiment":x,"revision":n,"format":"web",
        "title":name,"entry":"index.html","files":[{"path":"index.html","content":format!("<button>{name}</button>")},
        {"path":"view.css","content":"body { margin: 0 }"}],
        "workspace":[{"path":"src/view.ts","content":format!("render('{name}')")}]})
}

fn open(db: &Connection, p: &ProjectId, s: &SessionId, id: &str) -> Result<Value, ErrorInput> {
    SessionStore::exploration_read(
        Path::new(db.path().unwrap()),
        p,
        ExplorationQuery::Artifact {
            space: s.as_str().into(),
            version: id.into(),
            mode: Default::default(),
        },
    )
}

fn index(db: &Connection, s: &SessionId) -> Value {
    read::query(
        db,
        ExplorationQuery::Space {
            space: s.as_str().into(),
        },
    )
    .unwrap()["experiments"]
        .clone()
}

fn extract(db: &Connection, p: &ProjectId, s: &SessionId, x: &str, revision: i64) -> String {
    let args =
        json!({"kind":"extractArtifact","space":s.as_str(),"experiment":x,"revision":revision});
    let key = format!("{x}-snapshot-{revision}");
    assert!(command(db, p, s, &key, args.clone(), true).is_err());
    let result = command(db, p, s, &key, args.clone(), false).unwrap();
    assert_eq!(result, command(db, p, s, &key, args, false).unwrap());
    result
}

fn live(db: &Connection, s: &SessionId, x: &str, revision: i64) -> Result<Value, SessionError> {
    read::query(
        db,
        serde_json::from_value(
            json!({"kind":"workspace","experiment":x,"space":s.as_str(),"revision":revision}),
        )
        .unwrap(),
    )
}

#[test]
fn only_explicit_extraction_creates_material_and_snapshots_survive_edits_restart_and_finish() {
    let (_temp, p, a, db) = setup();
    let s = change(&db, &p, &a, "create", create("排版", None), true).unwrap();
    publish(&db, &s, "user", "看看书架");
    let x = start(&db, &p, &s, "begin");
    assert_eq!(x, start(&db, &p, &s, "begin"));
    assert!(
        command(
            &db,
            &p,
            &s,
            "empty",
            json!({"kind":"extractArtifact","revision":1,"space":s.as_str(),"experiment":x}),
            false
        )
        .is_err()
    );
    let pic = json!({"path":"shot.png","content":"iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=","encoding":"base64"});
    assert_eq!(
        command(&db, &p, &s, "a", page(&s, &x, 1, "A"), true).unwrap(),
        x
    );
    let mut b = page(&s, &x, 2, "B");
    b["files"].as_array_mut().unwrap().push(pic.clone());
    let worker = change(
        &db,
        &p,
        &s,
        "edit",
        Continue {
            space: s.as_str().into(),
            title: "布局".into(),
            fresh: true,
        },
        false,
    )
    .unwrap();
    command(&db, &p, &worker, "b", b, true).unwrap();
    assert!(live(&db, &s, &x, 2).is_err());
    assert!(command(&db, &p, &s, "stale", page(&s, &x, 2, "C"), true).is_err());
    let detail = &index(&db, &s)[0];
    assert_eq!(detail["versions"], json!([]));
    assert_eq!(detail["workspace"]["source"], worker.as_str());
    assert_eq!(detail["workspace"]["id"], x);
    let preview=read::query(&db,serde_json::from_value(json!({"kind":"workspace","space":s.as_str(),"experiment":x,"mode":"preview","revision":3})).unwrap()).unwrap();
    assert_eq!(preview["workspace"], json!([]));
    assert_eq!(preview["files"][2], pic);
    assert!(open(&db, &p, &s, &x).is_err());
    assert_eq!(
        db.query_row("SELECT count(*) FROM exploration_blobs", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        4
    );
    let v = extract(&db, &p, &s, &x, 3);
    assert!(
        command(
            &db,
            &p,
            &s,
            "duplicate",
            json!({"kind":"extractArtifact","revision":4,"space":s.as_str(),"experiment":x}),
            false
        )
        .is_err()
    );
    let material = open(&db, &p, &s, &v).unwrap();
    assert_eq!(material, preview);
    assert_eq!(
        db.query_row("SELECT count(*) FROM exploration_blobs", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        4
    );
    let metadata = read::query(
        &db,
        serde_json::from_value(
            json!({"kind":"artifact","space":s.as_str(),"version":v,"mode":"metadata"}),
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(metadata, index(&db, &s)[0]["versions"][0]);
    let manifest = metadata["manifest"].as_str().unwrap();
    crate::experiment::hold_original(&db, s.as_str(), &v, manifest, "definition:test").unwrap();
    let path = db.path().unwrap().to_string();
    drop(db);
    let db = ProjectDatabase::open(Path::new(&path), &p).unwrap();
    assert_eq!(
        live(&db, &s, &x, 3).unwrap()["workspace"][0]["content"],
        "render('B')"
    );
    command(&db, &p, &s, "c", page(&s, &x, 4, "C"), false).unwrap();
    assert_eq!(open(&db, &p, &s, &v).unwrap(), material);
    assert_eq!(index(&db, &s)[0]["versions"].as_array().unwrap().len(), 1);
    assert_eq!(
        live(&db, &s, &x, 5).unwrap()["workspace"][0]["content"],
        "render('C')"
    );
    let report = json!({"kind":"updateExperiment","space":s.as_str(),"experiment":x,"revision":5,"format":"document",
        "title":"报告","entry":"report.md","files":[{"path":"report.md","content":format!("![截图](shot.png) [试用](sdable-artifact:{v})")},pic]});
    command(&db, &p, &s, "report", report, true).unwrap();
    publish(&db, &s, "extract", "请提取这份报告");
    let r=command(&db,&p,&s,"snapshot",json!({"kind":"extractArtifact","space":s.as_str(),"experiment":x,"revision":6,"quote":"请提取这份报告"}),true).unwrap();
    let close = json!({"kind":"finishExperiment","space":s.as_str(),"experiment":x,"revision":7});
    db.execute_batch("CREATE TEMP TRIGGER fail_cleanup AFTER DELETE ON exploration_workspace_files WHEN OLD.workspace=1 BEGIN SELECT RAISE(ABORT,'stop'); END;").unwrap();
    assert!(command(&db, &p, &s, "end", close.clone(), false).is_err());
    assert_eq!(index(&db, &s)[0]["revision"], 7);
    assert!(live(&db, &s, &x, 6).is_ok());
    drop(db);
    let db = ProjectDatabase::open(Path::new(&path), &p).unwrap();
    for _ in 0..2 {
        command(&db, &p, &s, "end", close.clone(), false).unwrap();
    }
    assert!(command(&db, &p, &s, "late", page(&s, &x, 8, "late"), true).is_err());
    assert!(live(&db, &s, &x, 6).is_err());
    assert_eq!(open(&db, &p, &s, &v).unwrap(), material);
    assert_eq!(open(&db, &p, &s, &r).unwrap()["files"][1], pic);
    assert_eq!(
        crate::experiment::publication(&db, s.as_str(), &v, manifest, Some("definition:test"))
            .unwrap()["files"],
        material["files"]
    );
    let after = &index(&db, &s)[0];
    assert!(after["workspace"].is_null());
    assert!(after["finished"].is_number());
    assert_eq!(after["versions"].as_array().unwrap().len(), 2);
    assert_eq!(
        db.query_row("SELECT count(*) FROM exploration_blobs", [], |r| r
            .get::<_, i64>(0))
            .unwrap(),
        4
    );
    assert_eq!(
        db.query_row(
            "SELECT count(*) FROM exploration_workspace_files",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        0
    );
}

#[test]
fn session_work_inherits_one_home_and_moving_it_preserves_the_source() {
    use crate::authority::{CommandId, CreateChangeInput};
    use crate::authority_storage::AuthorityRepository;

    let (_temp, p, a, db) = setup();
    publish(&db, &a, "user", "比较布局");
    let origin = change(&db, &p, &a, "origin", create("首页", None), true).unwrap();
    let other = change(&db, &p, &a, "other", create("搜索", None), true).unwrap();
    publish(&db, &origin, "begin", "新建实验和变更");
    let experiment = command(
        &db,
        &p,
        &origin,
        "trial",
        json!({"kind":"startExperiment","title":"双栏"}),
        true,
    )
    .unwrap();
    let mut repo = AuthorityRepository::open_project(Path::new(db.path().unwrap()), &p).unwrap();
    let created = repo
        .create_change(
            &p,
            CommandId::from("create".to_string()),
            CreateChangeInput {
                title: "采用双栏".into(),
                description: "更新布局".into(),
                destination_ref: Some("main".into()),
                source_session: Some(origin.as_str().to_owned()),
                ..Default::default()
            },
        )
        .unwrap();
    let id = created.id.as_str();
    let catalog = || read::query(&db, ExplorationQuery::Catalog).unwrap();
    assert_eq!(
        catalog()["experimentSpaces"],
        json!([{"experiment":experiment,"space":origin.as_str()}])
    );
    assert_eq!(
        catalog()["changeSpaces"],
        json!([{"change":id,"space":origin.as_str()}])
    );
    command(&db,&p,&origin,"move",json!({"kind":"setRelation","change":id,"space":other.as_str(),"from":origin.as_str(),"linked":true}),false).unwrap();
    assert_eq!(
        catalog()["changeSources"],
        json!([{"change":id,"session":origin.as_str()}])
    );
    assert_eq!(
        catalog()["changeSpaces"],
        json!([{"change":id,"space":other.as_str()}])
    );
    assert_eq!(
        catalog()["experimentSpaces"],
        json!([{"experiment":experiment,"space":origin.as_str()}])
    );
    db.execute(
        "UPDATE exploration_spaces SET archived=1 WHERE id=?1",
        [other.as_str()],
    )
    .unwrap();
    assert!(
        command(
            &db,
            &p,
            &origin,
            "unassign",
            json!({"kind":"setRelation","change":id,"space":other.as_str(),"linked":false}),
            false
        )
        .is_err()
    );
}

#[test]
fn isolated_mutations_require_local_decision_integrity_and_matching_owner() {
    let (_temp, p, a, db) = setup();
    publish(&db, &a, "old", "结束并保留");
    let s = change(&db, &p, &a, "one", create("1", None), true).unwrap();
    let t = change(&db, &p, &a, "two", create("2", None), true).unwrap();
    let x = start(&db, &p, &s, "x");
    let y = start(&db, &p, &t, "y");
    assert!(command(&db, &p, &t, "bad", page(&s, &x, 1, "A"), true).is_err());
    assert!(command(&db, &p, &t, "bad", page(&t, &x, 1, "A"), false).is_err());
    for (key, value) in [
        ("entry", json!("../index.html")),
        ("files", json!([])),
        ("format", json!("document")),
        ("workspace", json!([{"path":"/a","content":"b"}])),
    ] {
        let mut bad = page(&s, &x, 1, "bad");
        bad[key] = value;
        assert!(command(&db, &p, &s, "bad", bad, true).is_err());
    }
    let mut broken = page(&s, &x, 1, "missing");
    broken["files"][0]["content"] = json!("<script src='missing.js'></script>");
    assert!(command(&db, &p, &s, "v", broken, true).is_err());
    assert_eq!(index(&db, &s)[0]["revision"], 1);
    command(&db, &p, &s, "v", page(&s, &x, 1, "A"), true).unwrap();
    let v = extract(&db, &p, &s, &x, 2);
    command(&db, &p, &t, "w", page(&t, &y, 1, "B"), true).unwrap();
    let w = extract(&db, &p, &t, &y, 2);
    assert!(live(&db, &t, &x, 2).is_err());
    assert!(open(&db, &p, &t, &v).is_err());
    let close = json!({"kind":"finishExperiment","experiment":x,"space":s.as_str(),"revision":3,"keep":[v],"quote":"结束并保留"});
    assert!(command(&db, &p, &s, "close", close.clone(), true).is_err());
    publish(&db, &s, "fresh", "还要继续");
    assert!(command(&db, &p, &s, "close", close.clone(), true).is_err());
    publish(&db, &s, "accept", "结束并保留");
    let mut wrong = close.clone();
    wrong["keep"] = json!([w]);
    assert!(command(&db, &p, &s, "close", wrong, true).is_err());
    let hash = material_bundle::digest("<button>A</button>");
    db.execute(
        "UPDATE exploration_blobs SET compressed=x'01' WHERE digest=?1",
        [&hash],
    )
    .unwrap();
    assert!(command(&db, &p, &s, "close", close.clone(), true).is_err());
    assert!(open(&db, &p, &s, &v).is_err());
    db.execute(
        "UPDATE exploration_blobs SET compressed=?2 WHERE digest=?1",
        params![
            hash,
            material_bundle::compress("<button>A</button>").unwrap()
        ],
    )
    .unwrap();
    assert_eq!(
        live(&db, &s, &x, 2).unwrap()["workspace"][0]["content"],
        "render('A')"
    );
    command(&db, &p, &s, "close", close, true).unwrap();
    assert_eq!(
        live(&db, &t, &y, 2).unwrap()["workspace"][0]["content"],
        "render('B')"
    );
    assert_eq!(db.query_row("SELECT count(*) FROM exploration_steps WHERE quote='结束并保留' AND citation IS NOT NULL AND source=?1",[s.as_str()],|r|r.get::<_,i64>(0)).unwrap(),1);
}

#[test]
fn workspace_and_snapshot_round_trip_large_files_and_check_lengths() {
    let (_temp, p, a, db) = setup();
    let s = change(&db, &p, &a, "create", create("大文件", None), true).unwrap();
    publish(&db, &s, "user", "迁入工作区");
    let x = start(&db, &p, &s, "begin");
    let html = format!("<title>原型</title><!--{}-->", "a".repeat(10 * 1024 * 1024));
    let size = html.len() as i64;
    let hash = material_bundle::digest(&html);
    let mut update = page(&s, &x, 1, "Prototype");
    update["files"][0]["content"] = json!(html);
    update["workspace"][0]["content"] = json!(html);
    command(&db, &p, &s, "import", update, true).unwrap();
    let snapshot = extract(&db, &p, &s, &x, 2);
    let path = db.path().unwrap().to_owned();
    drop(db);
    let db = ProjectDatabase::open(Path::new(&path), &p).unwrap();
    let data = live(&db, &s, &x, 2).unwrap();
    assert!(data["files"][0]["content"].as_str() == Some(&html));
    assert!(data["workspace"][0]["content"].as_str() == Some(&html));
    drop(data);
    let stored: i64 = db
        .query_row(
            "SELECT original_bytes FROM exploration_blobs WHERE digest=?1",
            [&hash],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(stored, size);
    for n in [size - 1, size + 1] {
        db.execute(
            "UPDATE exploration_blobs SET original_bytes=?1 WHERE digest=?2",
            params![n, &hash],
        )
        .unwrap();
        assert!(live(&db, &s, &x, 2).is_err());
        assert!(open(&db, &p, &s, &snapshot).is_err());
    }
    db.execute(
        "UPDATE exploration_blobs SET original_bytes=?1 WHERE digest=?2",
        params![size, &hash],
    )
    .unwrap();
    // A pre-upgrade resource has no length field.
    db.execute(
        "UPDATE exploration_blobs SET original_bytes=NULL WHERE digest<>?1",
        [&hash],
    )
    .unwrap();
    let finish = json!({"kind":"finishExperiment","space":s.as_str(),"experiment":x,"revision":3});
    command(&db, &p, &s, "finish", finish, false).unwrap();
    let frozen = open(&db, &p, &s, &snapshot).unwrap();
    assert!(frozen["files"][0]["content"].as_str() == Some(&html));
    assert_eq!(frozen["workspace"], json!([]));
}

#[test]
fn project_work_survives_linking_and_unlinking_without_copying_or_granting_access() {
    let (_temp, p, a, db) = setup();
    publish(&db, &a, "first", "先试一个交互");
    let id = command(
        &db,
        &p,
        &a,
        "solo",
        json!({"kind":"startExperiment","title":"导航"}),
        true,
    )
    .unwrap();
    let mut update = page(&a, &id, 1, "入口");
    update.as_object_mut().unwrap().remove("space");
    command(&db, &p, &a, "update", update, true).unwrap();
    let version = command(
        &db,
        &p,
        &a,
        "freeze",
        json!({"kind":"extractArtifact","experiment":id,"revision":2}),
        false,
    )
    .unwrap();
    let catalog = || read::query(&db, ExplorationQuery::Catalog).unwrap();
    assert_eq!(catalog()["experiments"][0]["id"], id);
    assert_eq!(catalog()["conversations"][0]["id"], a.as_str());
    assert_eq!(catalog()["experimentSpaces"], json!([]));
    assert_eq!(
        read::query(&db, ExplorationQuery::Index).unwrap()["spaces"],
        json!([])
    );
    let pinned = catalog()["experiments"][0]["versions"][0]["manifest"]
        .as_str()
        .unwrap()
        .to_string();
    let s = change(&db, &p, &a, "space-a", create("前端", None), false).unwrap();
    let other = change(&db, &p, &a, "space-b", create("体验", None), false).unwrap();
    let link = |key: &str, space: &SessionId, linked: bool| {
        command(
            &db,
            &p,
            &a,
            key,
            json!({"kind":"setRelation","experiment":id,"space":space.as_str(),"linked":linked}),
            true,
        )
    };
    link("a", &s, true).unwrap();
    link("again", &s, true).unwrap();
    assert!(link("stale", &other, true).is_err());
    command(&db,&p,&a,"move",json!({"kind":"setRelation","experiment":id,"from":s.as_str(),"space":other.as_str(),"linked":true}),true).unwrap();
    assert_eq!(index(&db, &s), json!([]));
    assert_eq!(index(&db, &other)[0]["revision"], 3);
    assert_eq!(
        catalog()["experimentSpaces"],
        json!([{"space":other.as_str(),"experiment":id}])
    );
    let read_as = |session: &SessionId| {
        read::query(
            &db,
            ExplorationQuery::AgentContent {
                session: session.as_str().into(),
                query: Box::new(
                    serde_json::from_value(
                        json!({"kind":"workspace","experiment":id,"revision":2}),
                    )
                    .unwrap(),
                ),
            },
        )
    };
    assert!(read_as(&a).is_ok());
    assert!(read_as(&other).is_err());
    assert!(link("missing", &SessionId::from("missing".to_string()), true).is_err());
    assert!(
        command(
            &db,
            &p,
            &a,
            "ambiguous",
            json!({"kind":"setRelation","experiment":id,"linked":true}),
            true
        )
        .is_err()
    );
    crate::experiment::hold_original(&db, "", &version, &pinned, "definition:one").unwrap();
    assert!(link("undo", &s, false).is_err());
    link("undo-b", &other, false).unwrap();
    assert_eq!(index(&db, &s), json!([]));
    assert_eq!(catalog()["experiments"][0]["revision"], 3);
    assert!(
        crate::experiment::publication(&db, "", &version, &pinned, Some("definition:one")).is_ok()
    );
    assert!(
        crate::experiment::publication(&db, "", &version, "incorrect", Some("definition:one"))
            .is_err()
    );
}
