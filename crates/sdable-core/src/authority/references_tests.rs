#![cfg(test)]
use crate::ProjectId;
use crate::authority::{
    CommandId, CreateChangeInput, RequirementDefinition, RequirementKind, RequirementOperation,
    legacy_scope::*, references::Original,
};
use crate::authority_storage::AuthorityRepository;

fn historical_draft(
    repo: &mut AuthorityRepository,
    project: &ProjectId,
    command: CommandId,
    input: CreateChangeInput,
) -> Result<super::ChangeRecord, super::AuthorityError> {
    let tx = repo.db.transaction().unwrap();
    let result = super::create_observed_draft_in(
        &tx,
        project,
        command,
        input,
        &super::DraftGitObservation {
            ref_name: "main".into(),
            commit: "material".into(),
        },
        None,
    )?;
    tx.commit().unwrap();
    Ok(result)
}

fn raw(id: &str, content: &str) -> Commitment {
    Commitment {
        key: id.into(),
        content: content.into(),
        scenarios: vec!["Open detail".into()],
        versions: vec![],
    }
}
fn input(req: Commitment) -> CreateChangeInput {
    CreateChangeInput {
        title: "Board".into(),
        description: "Improve navigation".into(),
        destination_ref: Some("main".into()),
        legacy_scope: Some(LegacyScope {
            plan: "Read the proposal".into(),
            requirements: vec![req],
            materials: vec![],
            revision: Some(SpecRevision::Proposed {
                text: "## Navigation".into(),
            }),
        }),
        ..Default::default()
    }
}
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
fn direct_creation_replay_and_stable_local_and_imported_identities() {
    let project = ProjectId::from("p".to_owned());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    let cmd = CommandId::from("one".to_owned());
    let req = input(raw("read", "Can read"));
    assert!(
        repo.create_change(&project, cmd.clone(), req.clone())
            .is_err()
    );
    let created = historical_draft(&mut repo, &project, cmd.clone(), req.clone()).unwrap();
    assert!(!crate::authority::first_start_qualified(&created));
    let mut pending = req.clone();
    pending.pending_workflow = true;
    let waiting = historical_draft(
        &mut repo,
        &project,
        CommandId::from("pending".to_string()),
        pending,
    )
    .unwrap();
    assert!(!crate::authority::first_start_qualified(&waiting));
    assert_eq!(
        repo.creation_command_receipt(&project, &cmd)
            .unwrap()
            .unwrap(),
        created
    );
    assert!(
        repo.create_change(&project, cmd.clone(), input(raw("read", "Can edit")))
            .is_err()
    );
    drop(repo);
    let mut repo = AuthorityRepository::open_project(&path, &project).unwrap();
    assert_eq!(repo.create_change(&project, cmd, req).unwrap(), created);
    let mut change = repo.change(&project, &created.id).unwrap();
    assert_eq!(change.legacy_scope, created.legacy_scope);
    assert!(change.definition_documents.is_none());
    let mut revised = change.legacy_scope.clone().unwrap();
    revised.requirements[0].content = "Can read all".into();
    revised.requirements.insert(0, raw("update", "Can edit"));
    let projected = revised.project(&change.id);
    assert_eq!(change.requirements[0].id, projected[1].id);
    assert_ne!(
        change.requirements[0].content_fingerprint,
        projected[1].content_fingerprint
    );
    revised.requirements.push(raw("update", "Bad duplicate"));
    assert!(revised.validate().is_err());
    super::definition::project_definition_requirements(&mut change, vec![import("A"), import("B")])
        .unwrap();
    let before = change.requirements.clone();
    super::definition::project_definition_requirements(&mut change, vec![import("B"), import("A")])
        .unwrap();
    assert_eq!(
        change.requirements,
        vec![before[0].clone(), before[2].clone(), before[1].clone()]
    );
    change.verify_legacy_scope().unwrap();
    change.requirements[0].content = "rewritten".into();
    assert!(change.verify_legacy_scope().is_err());
    assert!(!crate::authority::first_start_qualified(&change));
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
    let make = |area: &str| {
        let mut it = input(raw("match", area));
        let d = it.legacy_scope.as_mut().unwrap();
        d.materials.push(Original {
            space: "space".into(),
            version: "v21".into(),
            manifest: manifest.clone(),
        });
        d.requirements[0].versions.push("v21".into());
        it
    };
    let cmd = |s: &str| CommandId::from(s.to_string());
    assert!(
        repo.create_change(&project, cmd("a"), make("Layout"))
            .is_err()
    );
    extract(2).apply(&repo.db, "v21", origin()).unwrap();
    let mut wrong = make("Layout");
    wrong.legacy_scope.as_mut().unwrap().materials[0].manifest = "wrong".into();
    assert!(historical_draft(&mut repo, &project, cmd("a"), wrong).is_err());
    let a = historical_draft(&mut repo, &project, cmd("a"), make("Layout")).unwrap();
    let mut standalone = make("Interaction");
    standalone.legacy_scope.as_mut().unwrap().materials[0]
        .space
        .clear();
    let b = historical_draft(&mut repo, &project, cmd("b"), standalone).unwrap();
    assert_ne!(a.requirement_keys, b.requirement_keys);
    let original = Original {
        space: String::new(),
        version: "v21".into(),
        manifest: manifest.clone(),
    };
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
    assert!(draft.legacy_scope.is_none() && draft.requirements.is_empty());
    assert!(!crate::authority::first_start_qualified(&draft));
    assert!(repo.db.query_row("SELECT delivery_json IS NULL AND draft_originals_json IS NOT NULL FROM change_definitions WHERE change_id=?1", [draft.id.as_str()], |row| row.get::<_,bool>(0)).unwrap());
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
    assert_eq!(
        repo.create_change(&project, cmd("a"), make("Layout"))
            .unwrap(),
        a
    );
    assert!(
        repo.create_change(
            &project,
            cmd("also-v21"),
            CreateChangeInput {
                title: "Other".into(),
                draft_originals: draft.draft_originals.clone(),
                ..Default::default()
            }
        )
        .is_ok()
    );
    assert_eq!(repo.change(&project, &saved.id).unwrap(), saved);
    for change in [a, b, saved] {
        let actual = repo.change(&project, &change.id).unwrap();
        assert_eq!(actual.legacy_scope, change.legacy_scope);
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

#[test]
fn draft_originals_cannot_grant_start_or_replace_legacy_scopes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("project.sqlite");
    let project = ProjectId::from("p".to_owned());
    let mut repo = AuthorityRepository::create_project(&path, &project).unwrap();
    let created = historical_draft(
        &mut repo,
        &project,
        CommandId::from("create".to_owned()),
        input(raw("entry", "Can open")),
    )
    .unwrap();
    let cmd = CommandId::from("edit".to_owned());
    let updated = repo.update_change(
        &project,
        &created.id,
        std::slice::from_ref(&cmd),
        &[],
        |state| {
            Ok(state.update_draft_definition(
                &project,
                &created.id,
                cmd.clone(),
                created.revision,
                "Board".into(),
                created.description.clone(),
                vec![],
                vec![],
                vec![],
                None,
                Some(vec![Original {
                    space: String::new(),
                    version: "v".into(),
                    manifest: "m".into(),
                }]),
            )?)
        },
    );
    assert!(updated.is_err());
    assert_eq!(repo.change(&project, &created.id).unwrap(), created);
    assert!(!crate::authority::first_start_qualified(&created));
}

#[test]
fn revision_proposals_are_copyable_and_paths_are_project_relative() {
    let mut d = input(raw("path", "Navigation")).legacy_scope.unwrap();
    for path in [
        "../secret.md",
        "/tmp/a.md",
        "docs/.git/hidden.md",
        "D:\\drive.md",
        "docs/note.txt",
        "a//b.md",
    ] {
        d.revision = Some(SpecRevision::Markdown {
            path: path.into(),
            original: "old".into(),
            text: "new".into(),
        });
        assert!(d.validate().is_err());
    }
    d.revision = Some(SpecRevision::Markdown {
        path: "docs/约定.md".into(),
        original: "old".into(),
        text: "new".into(),
    });
    d.validate().unwrap();
}
