#![cfg(test)]
use super::*;
use crate::authority::{CommandId, DefinitionDocuments, first_start_qualified};
use crate::authority_storage::AuthorityRepository;
use crate::project_storage::upgrade::{self, DEFINITION_ONLY_STEP, STEPS, migrate, version};
use std::path::Path;

fn seeded(dir: &Path) -> (std::path::PathBuf, ProjectId, Connection) {
    let (path, project, mut db) = upgrade::historical(dir, &[]);
    for step in STEPS
        .iter()
        .take_while(|s| s.from < DEFINITION_ONLY_STEP.from)
    {
        migrate(&mut db, &project, step).unwrap();
    }
    db.execute_batch(r#"INSERT INTO changes(id,title,description,stage,execution_state,revision,
        stage_entry_times_json,spec_keys_json,principle_keys_json,workspace_id,workspace_state,workspace_revision)
        VALUES ('c','Title','Description','Draft','idle',0,'{"Draft":1}','[]','[]','w','planned',0);
        INSERT INTO change_definitions(change_id,fingerprint,spec_impacts_json,delivery_json,worker_discussion_json)
        VALUES('c','prior','[]','{"plan":"Original intent","requirements":[{"key":"a","content":"Can open","scenarios":["Open it"],"versions":[]}],"materials":[],"revision":{"kind":"proposed","text":"Suggestion"}}','{"excerpt":["Private background"]}');
        INSERT INTO change_requirements VALUES('r','c',0,'outcome','','added','Can open','["Open it"]','old');
        INSERT INTO definition_plan_projects VALUES('p',1,0,0,NULL);
        INSERT INTO definition_plan_project_versions VALUES('v','p',1,'{"version":1,"locale":"en-US","description":"original","delivery":{"plan":"old"}}','identity',NULL,NULL,1,'create',NULL);
        INSERT INTO definition_plan_project_receipts(request_id,payload_digest,material_commit,version_id,raw_payload_digest) VALUES('request','digest','material','v',lower(hex(zeroblob(32))));
        "#).unwrap();
    (path, project, db)
}

#[test]
fn archives_unmatched_text_removes_authority_and_preserves_replay_after_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (path, project, mut db) = seeded(dir.path());
    let mut value = crate::authority_storage::read::project_change(&db, "c")
        .unwrap()
        .unwrap();
    let scope: String = db
        .query_row("SELECT delivery_json FROM change_definitions", [], |r| {
            r.get(0)
        })
        .unwrap();
    value["delivery"] = serde_json::from_str(&scope).unwrap();
    let basis = stable_id(
        "payload",
        &format!(
            "create|{}|Title|Description|[]|[]|[]|None|[]{}",
            project.as_str(),
            stable_id("delivery", &scope)
        ),
    );
    let receipt = json!({"Change":value});
    db.execute(
        "INSERT INTO authority_command_receipts VALUES('authority','create',?1,'Change',?2)",
        (&basis, receipt.to_string()),
    )
    .unwrap();
    db.execute("INSERT INTO authority_command_receipts VALUES('authority','edit','edit-basis','Changes',?1)",[json!({"Changes":[value]}).to_string()]).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
    assert!(db.query_row("SELECT count(*)=0 FROM pragma_table_info('change_definitions') WHERE name IN ('delivery_json','worker_discussion_json')",[],|r|r.get::<_,bool>(0)).unwrap());
    assert!(db.query_row("SELECT count(*)=1 AND payload_json LIKE '%Original intent%' AND payload_json LIKE '%Can open%' AND payload_json LIKE '%Suggestion%' AND payload_json NOT LIKE '%Private background%' FROM change_history_events WHERE kind='importedNote'",[],|r|r.get::<_,bool>(0)).unwrap());
    assert_eq!(db.query_row("SELECT original_digest FROM project_upgrade_archive WHERE source='command' AND record_id='create'",[],|r|r.get::<_,String>(0)).unwrap(),basis);
    assert!(db.query_row("SELECT count(*)=1 FROM project_upgrade_archive WHERE source='discussion' AND payload_json LIKE '%Private background%'",[],|r|r.get::<_,bool>(0)).unwrap());
    assert!(db.query_row("SELECT count(*)=1 FROM authority_command_receipts WHERE payload_basis='edit-basis' AND json_type(outcome_json,'$.Changes[0].delivery') IS NULL AND json_array_length(outcome_json,'$.Changes[0].requirements')=0",[],|r|r.get::<_,bool>(0)).unwrap());
    assert!(db.query_row("SELECT NOT verified AND json_type(review_json,'$.delivery') IS NULL AND raw_payload_digest=lower(hex(zeroblob(32))) AND fingerprint='identity' FROM definition_plan_project_versions JOIN definition_plan_project_receipts USING(version_id)",[],|r|r.get::<_,bool>(0)).unwrap());
    migrate(&mut db, &project, &upgrade::IDEAS_STEP).unwrap();
    migrate(&mut db, &project, &upgrade::THREAD_STEP).unwrap();
    migrate(&mut db, &project, &upgrade::IDEA_REFERENCE_STEP).unwrap();
    drop(db);
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    let cmd = CommandId::from("create".to_owned());
    let created = repo
        .creation_command_receipt(&project, &cmd)
        .unwrap()
        .unwrap();
    assert_eq!(created.id.as_str(), "c");
    assert!(!first_start_qualified(&created));
    assert!(created.requirement_keys.is_empty() && created.requirements.is_empty());
    assert_eq!(created, repo.change(&project, &created.id).unwrap());
    let input = crate::authority::CreateChangeInput {
        title: "Title".into(),
        description: "Description".into(),
        ..Default::default()
    };
    assert_eq!(
        created,
        repo.create_change(&project, cmd.clone(), input.clone())
            .unwrap()
    );
    assert!(
        repo.create_change(
            &project,
            cmd,
            crate::authority::CreateChangeInput {
                title: "Another".into(),
                ..input
            }
        )
        .is_err()
    );
}

#[test]
fn failed_conversion_rolls_back_data_and_schema_and_can_retry() {
    let dir = tempfile::tempdir().unwrap();
    let (_, project, mut db) = seeded(dir.path());
    db.execute("UPDATE changes SET stage='Running'", [])
        .unwrap();
    assert!(migrate(&mut db, &project, &DEFINITION_ONLY_STEP).is_err());
    assert_eq!(version(&db).unwrap(), DEFINITION_ONLY_STEP.from);
    assert!(db.query_row("SELECT json_extract(delivery_json,'$.plan')='Original intent' AND EXISTS(SELECT 1 FROM change_requirements WHERE kind='outcome') FROM change_definitions",[],|r|r.get::<_,bool>(0)).unwrap());
    db.execute("UPDATE changes SET stage='Draft'", []).unwrap();
    migrate(&mut db, &project, &DEFINITION_ONLY_STEP).unwrap();
}

#[test]
fn only_unique_matching_scenarios_can_link_an_original_to_a_signed_definition() {
    let dir = tempfile::tempdir().unwrap();
    let (_, _, db) = seeded(dir.path());
    db.execute("UPDATE change_requirements SET kind='openSpec'", [])
        .unwrap();
    let mut change: ChangeRecord = serde_json::from_value(
        crate::authority_storage::read::project_change(&db, "c")
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    let docs = DefinitionDocuments {
        proposal: "P".into(),
        design: "D".into(),
        tasks: "T".into(),
        ..Default::default()
    };
    change.definition_fingerprint = Some(definition_documents_fingerprint(&docs));
    change.definition_documents = Some(docs);
    let scope:Scope=serde_json::from_value(json!({"plan":"Description","materials":[{"version":"v","manifest":"m"}],
        "requirements":[{"key":"a","content":"Can open","scenarios":["Open it"],"versions":["v"]}]})).unwrap();
    for duplicate in [true, false] {
        let mut invalid = change.clone();
        if duplicate {
            invalid.requirements.push(change.requirements[0].clone());
        } else {
            invalid.requirements[0].scenarios.clear();
        }
        assert!(!apply_scope(&mut invalid, &scope, true).unwrap().is_empty());
        assert!(invalid.references().is_empty());
        assert_eq!(invalid.draft_originals, scope.materials);
        assert!(!first_start_qualified(&invalid));
    }
    assert!(apply_scope(&mut change, &scope, true).unwrap().is_empty());
    assert_eq!(change.references()[0].requirements, ["Can open"]);
    assert_eq!(change.original_versions(&change.requirements[0]), ["v"]);
    assert!(first_start_qualified(&change));
}
