#![cfg(test)]
use crate::ProjectId;
use crate::authority::{
    CommandId, CreateChangeInput, RequirementDefinition, RequirementKind, RequirementOperation,
    references::Original,
};
use crate::authority_storage::AuthorityRepository;

fn import(name: &str) -> RequirementDefinition {
    RequirementDefinition {
        kind: RequirementKind::OpenSpec,
        spec: "board".into(),
        operation: RequirementOperation::Added,
        content: name.into(),
        scenarios: vec![],
    }
}

#[test]
fn two_changes_keep_separate_responsibilities_after_more_snapshots_and_restart() {
    use crate::experiment::{Format, Operation::*, Origin};
    let project = ProjectId::from("p".to_owned());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    repo.db.execute_batch("INSERT INTO exploration_profiles(id,name) VALUES('a','Alex');
      INSERT INTO exploration_spaces(id,owner,title,created,provisional) VALUES('space','a','Board',1,0)").unwrap();
    let origin = || Origin {
        source: None,
        recorder: "me",
        citation: None,
        stamp: 1,
    };
    let update = |revision| {
        UpdateExperiment{space:"space".into(),experiment:"exp".into(),revision,title:"Board".into(),format:Format::Web,entry:"index.html".into(),files:vec![serde_json::from_value(serde_json::json!({"path":"index.html","content":format!("<button>{revision}</button>")})).unwrap()],workspace:vec![]}
    };
    let extract = |revision| ExtractArtifact {
        space: "space".into(),
        experiment: "exp".into(),
        revision,
        quote: None,
    };
    StartExperiment {
        space: "space".into(),
        title: "Try".into(),
    }
    .apply(&repo.db, "exp", origin())
    .unwrap();
    update(1).apply(&repo.db, "exp", origin()).unwrap();
    let manifest: String = repo
        .db
        .query_row(
            "SELECT manifest FROM exploration_workspaces WHERE experiment='exp'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let cmd = |s: &str| CommandId::from(s.to_string());
    extract(2).apply(&repo.db, "v21", origin()).unwrap();
    let original = Original {
        space: String::new(),
        version: "v21".into(),
        manifest: manifest.clone(),
    };
    let mut wrong = original.clone();
    wrong.manifest = "wrong".into();
    assert!(
        repo.create_change(
            &project,
            cmd("wrong"),
            CreateChangeInput {
                title: "Other".into(),
                draft_originals: vec![wrong],
                ..Default::default()
            }
        )
        .is_err()
    );
    let draft = repo
        .create_change(
            &project,
            cmd("reference-draft"),
            CreateChangeInput {
                title: "List".into(),
                description: "Implement the list only".into(),
                draft_originals: vec![original.clone()],
                ..Default::default()
            },
        )
        .unwrap();
    assert!(draft.requirements.is_empty());
    assert!(!crate::authority::first_start_qualified(&draft));
    assert!(repo.db.query_row("SELECT draft_originals_json IS NOT NULL FROM change_definitions WHERE change_id=?1", [draft.id.as_str()], |row| row.get::<_,bool>(0)).unwrap());
    assert_eq!(repo.change(&project, &draft.id).unwrap(), draft);
    assert_eq!(
        repo.creation_command_receipt(&project, &cmd("reference-draft"))
            .unwrap(),
        Some(draft.clone())
    );
    use crate::authority::{
        DefinitionDocuments, definition_documents_fingerprint, references::DefinitionReference,
    };
    let docs = DefinitionDocuments {
        proposal: "List".into(),
        design: "Cards".into(),
        tasks: "Build".into(),
        references: vec![DefinitionReference {
            original,
            requirements: vec!["Layout".into()],
        }],
        ..Default::default()
    };
    let fingerprint = definition_documents_fingerprint(&docs);
    let mut changed = docs.clone();
    changed.references[0].original.version = "v22".into();
    assert_ne!(definition_documents_fingerprint(&changed), fingerprint);
    assert!(
        changed
            .check_draft_originals(&draft.draft_originals)
            .is_err()
    );
    assert!(docs.validate_references(["Layout", "Layout"]).is_err());
    assert!(docs.validate_references(["Interaction"]).is_err());
    let saved = repo
        .record_definition(
            &project,
            &draft.id,
            cmd("save-reference"),
            draft.revision,
            "main".into(),
            "commit".into(),
            fingerprint,
            docs,
            vec![],
            vec![import("Layout"), import("Interaction")],
        )
        .unwrap();
    assert!(saved.draft_originals.is_empty());
    assert!(crate::authority::first_start_qualified(&saved));
    assert_eq!(saved.original_versions(&saved.requirements[0]), ["v21"]);
    assert!(saved.original_versions(&saved.requirements[1]).is_empty());
    update(3).apply(&repo.db, "exp", origin()).unwrap();
    extract(4).apply(&repo.db, "v22", origin()).unwrap();
    FinishExperiment {
        space: "space".into(),
        experiment: "exp".into(),
        revision: 5,
        keep: vec![],
        quote: None,
    }
    .apply(&repo.db, "exp", origin())
    .unwrap();
    drop(repo);
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    let other = repo
        .create_change(
            &project,
            cmd("other"),
            CreateChangeInput {
                title: "Other".into(),
                draft_originals: draft.draft_originals.clone(),
                ..Default::default()
            },
        )
        .unwrap();
    for change in [other, saved] {
        let actual = repo.change(&project, &change.id).unwrap();
        assert_eq!(actual, change);
        let published = repo.change_original(&project, &change.id, "v21").unwrap();
        assert_eq!(published["files"][0]["content"], "<button>1</button>");
        assert!(published.get("workspace").is_none());
        assert!(repo.change_original(&project, &change.id, "v22").is_err());
        assert!(
            repo.change_original(&ProjectId::from("other".to_string()), &change.id, "v21")
                .is_err()
        );
        assert_eq!(actual.requirements, change.requirements);
        assert!(repo.db.query_row("SELECT EXISTS(SELECT 1 FROM exploration_holds WHERE version='v21' AND owner=?1)",[format!("definition:{}",change.id.as_str())],|r|r.get::<_,bool>(0)).unwrap());
    }
    assert_eq!(
        crate::experiment::detail(&repo.db, "space", "v21", Default::default()).unwrap()["files"]
            [0]["content"],
        "<button>1</button>"
    );
}
