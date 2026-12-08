#![cfg(test)]
use super::*;
use crate::control_plane::{behavior::BehaviorController, change::ChangeController};
use sdable_core::{
    authority::{
        ChangeId, CommandId, CreateChangeInput, Stage,
        cleanup::{CleanupKind, CleanupStep},
    },
    authority_storage::AuthorityRepository,
};
use std::{path::Path, process::Command};

fn git(source: &Path, args: &[&str]) -> String {
    let result = Command::new("git")
        .current_dir(source)
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap().trim().to_owned()
}

#[test]
fn cancelled_plan_uses_fresh_git_basis_and_replays_without_reading_git() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir(&source).unwrap();
    let project = ProjectId::from("plan-copy".to_owned());
    let mut repo =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite3"), &project).unwrap();
    let old = repo
        .create_change_observed(
            &project,
            CommandId::from("original".to_owned()),
            CreateChangeInput {
                title: "Original plan".into(),
                description: "Original description".into(),
                destination_ref: Some("old-target".into()),
                ..Default::default()
            },
            "old-target".into(),
            "old-commit".into(),
        )
        .unwrap();
    let cleanup = repo
        .update_change(&project, &old.id, &[], &[], |store| {
            store
                .begin_cleanup(&project, &old.id, old.revision, CleanupKind::Delete)
                .map_err(Into::into)
        })
        .unwrap()
        .key();
    repo.update_change(&project, &old.id, &[], &[], |store| {
        for step in CleanupStep::ORDER {
            store.acknowledge_cleanup_step(&cleanup, step)?;
        }
        store.finish_cleanup(&cleanup).map_err(Into::into)
    })
    .unwrap();
    let cancelled = repo.change(&project, &old.id).unwrap();
    assert_eq!(cancelled.stage, Stage::Cancelled);
    let principles = dir.path().join("principles.json");
    let changes = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&principles),
        principles,
        None,
    ));
    changes
        .behavior
        .register(&project, dir.path().join("project.sqlite3"))
        .unwrap();
    let resources = dir.path().join("resources");
    std::fs::create_dir(&resources).unwrap();
    changes
        .register(project.clone(), repo, resources.clone())
        .unwrap();

    let session = crate::git::test_session();
    let command = CommandId::from("copy".to_owned());
    let copy = |source_id: &ChangeId| {
        create_draft_from_plan_in_project(
            &session,
            &resources,
            &changes,
            &project,
            source_id,
            cancelled.revision,
            command.clone(),
            || Ok(source.clone()),
            |_, _| Ok(()),
        )
    };
    assert!(copy(&cancelled.id).is_err());
    assert_eq!(
        changes
            .authority
            .read_owned(&project, |repo| {
                repo.cancelled_plan_draft_receipt(
                    &project,
                    &cancelled.id,
                    cancelled.revision,
                    &command,
                )
                .map_err(ErrorInput::from)
            })
            .unwrap(),
        None
    );

    git(&source, &["init", "-b", "fresh-target"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "Initial",
        ],
    );
    let commit = git(&source, &["rev-parse", "HEAD"]);
    git(&source, &["switch", "-c", "retired"]);
    let config = source.join("openspec/config.yaml");
    std::fs::create_dir(config.parent().unwrap()).unwrap();
    let retired = "schema: sdable-schema-v3\n";
    std::fs::write(&config, retired).unwrap();
    git(&source, &["add", "openspec/config.yaml"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "Retired workflow",
        ],
    );
    assert!(copy(&cancelled.id).is_err());
    assert_eq!(std::fs::read_to_string(&config).unwrap(), retired);
    git(&source, &["switch", "fresh-target"]);
    let fields = |command: &str, target: &str| {
        create_change_in_project(
            &session,
            &resources,
            &changes,
            &project,
            &source,
            command.to_owned().into(),
            CreateChangeInput {
                title: "Form".into(),
                description: "Form description".into(),
                destination_ref: Some(target.into()),
                ..Default::default()
            },
            None,
        )
    };
    let failure = fields("form", "retired").unwrap_err();
    assert!(format!("{failure:?}").contains("Sdable workflow sdable-schema-v3 is unavailable"));
    assert!(
        changes
            .authority
            .read_owned(&project, |repo| {
                repo.creation_outcome(&project, &"form".to_owned().into())
                    .map_err(ErrorInput::from)
            })
            .unwrap()
            .is_none()
    );
    let draft = fields("form", "fresh-target").unwrap();
    assert_eq!(draft.stage, Stage::Draft);
    git(&source, &["merge", "--ff-only", "retired"]);
    assert_eq!(fields("form", "fresh-target").unwrap(), draft);
    let package = resources.join("openspec/package/schemas/sdable-schema-v1");
    std::fs::create_dir_all(package.join("templates")).unwrap();
    std::fs::write(
        package.join("schema.yaml"),
        "name: sdable-schema-v1\nversion: 1\n",
    )
    .unwrap();
    std::fs::write(
        package.join("governance-model.yaml"),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../resources/sdable-governance/sdable-schema-v1/governance-model.yaml"
        )),
    )
    .unwrap();
    std::fs::write(package.join("templates/tasks.md"), "first").unwrap();
    for schema in ["sdable-schema-v1", "external-workflow"] {
        std::fs::create_dir_all(config.parent().unwrap()).unwrap();
        std::fs::write(&config, format!("schema: {schema}\n")).unwrap();
        git(&source, &["add", "openspec/config.yaml"]);
        git(
            &source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
                "commit",
                "-m",
                schema,
            ],
        );
        let target = git(&source, &["rev-parse", "HEAD"]);
        if schema == sdable_core::openspec::SDABLE_SCHEMA_NAME {
            let sql = rusqlite::Connection::open(dir.path().join("project.sqlite3")).unwrap();
            sql.execute_batch("CREATE TRIGGER fail_pin BEFORE INSERT ON effect_receipts BEGIN SELECT RAISE(ABORT, 'pin receipt failure'); END;").unwrap();
            let count = || {
                sql.query_row("SELECT count(*) FROM changes", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap()
            };
            let before = count();
            assert!(
                fields(schema, &target)
                    .unwrap_err()
                    .as_error()
                    .to_string()
                    .contains("pin receipt failure")
            );
            assert_eq!(count(), before);
            let receipt = sql
                .query_row(
                    "SELECT count(*) FROM authority_command_receipts WHERE command_id=?1",
                    [schema],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap();
            assert_eq!(receipt, 0);
            sql.execute_batch("DROP TRIGGER fail_pin").unwrap();
        }
        let draft = fields(schema, &target).unwrap();
        assert_eq!(draft.stage, Stage::Draft);
        let pin = crate::commands::context_governance::creation_pin(
            &session,
            &source,
            &changes,
            &project,
            Some(&draft.id),
        )
        .unwrap();
        if schema == sdable_core::openspec::SDABLE_SCHEMA_NAME {
            let saved = pin.unwrap();
            let copied = create_draft_from_plan_in_project(
                &session,
                &resources,
                &changes,
                &project,
                &cancelled.id,
                cancelled.revision,
                CommandId::from("formal-copy".to_owned()),
                || Ok(source.clone()),
                |_, _| Ok(()),
            )
            .unwrap();
            let copied_pin = crate::commands::context_governance::creation_pin(
                &session,
                &source,
                &changes,
                &project,
                Some(&copied.id),
            )
            .unwrap();
            assert_eq!(copied_pin.as_deref(), Some(saved.as_slice()));
            assert_eq!(git(&source, &["rev-parse", "HEAD"]), target);
            assert!(git(&source, &["status", "--porcelain"]).is_empty());
            assert_eq!(
                saved,
                sdable_core::openspec::formal_package_pin(&resources)
                    .unwrap()
                    .as_bytes()
            );
            assert!(draft.definition_documents.is_none());
            assert!(!source.join("openspec/changes").exists());
            std::fs::write(package.join("templates/tasks.md"), "replacement").unwrap();
            assert_ne!(
                saved,
                sdable_core::openspec::formal_package_pin(&resources)
                    .unwrap()
                    .as_bytes()
            );
            let another = fields("another-command", &target).unwrap();
            assert_ne!(another.id, draft.id);
            assert_eq!(fields(schema, &target).unwrap(), draft);
            assert_eq!(
                crate::commands::context_governance::creation_pin(
                    &session,
                    &source,
                    &changes,
                    &project,
                    Some(&draft.id)
                )
                .unwrap()
                .unwrap(),
                saved
            );
        } else {
            assert!(pin.is_none());
        }
    }
    git(&source, &["switch", "-c", "copy-target", &commit]);
    let created = copy(&cancelled.id).unwrap();
    assert_eq!(created.destination_ref.as_deref(), Some("copy-target"));
    let observation = created.observation.as_ref().unwrap();
    assert_eq!(observation.commit, commit);
    let graph = session
        .history(
            &source,
            created.destination_ref.as_deref().unwrap(),
            &observation.commit,
        )
        .unwrap();
    let history = serde_json::to_value(graph).unwrap();
    assert_eq!(history["currentCommit"], commit);
    assert_eq!(history["observationCommit"], commit);
    assert_eq!(history["commitsAhead"], 0);

    std::fs::rename(&source, dir.path().join("unavailable")).unwrap();
    assert_eq!(copy(&cancelled.id).unwrap(), created);
}

#[test]
fn committed_config_yml_selects_the_formal_workflow_and_rejects_retired_workflows() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("source");
    std::fs::create_dir(&source).unwrap();
    let project = ProjectId::from("config-yml".to_owned());
    let repo =
        AuthorityRepository::create_project(&dir.path().join("project.sqlite3"), &project).unwrap();
    let principles = dir.path().join("principles.json");
    let changes = ChangeController::new(BehaviorController::new(
        crate::config_store::principle_fixture(&principles),
        principles,
        None,
    ));
    changes
        .behavior
        .register(&project, dir.path().join("project.sqlite3"))
        .unwrap();
    let resources = dir.path().join("resources");
    let package = resources.join("openspec/package/schemas/sdable-schema-v1");
    std::fs::create_dir_all(package.join("templates")).unwrap();
    std::fs::write(
        package.join("schema.yaml"),
        "name: sdable-schema-v1\nversion: 1\n",
    )
    .unwrap();
    std::fs::write(
        package.join("governance-model.yaml"),
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../resources/sdable-governance/sdable-schema-v1/governance-model.yaml"
        )),
    )
    .unwrap();
    std::fs::write(package.join("templates/tasks.md"), "tasks").unwrap();
    changes
        .register(project.clone(), repo, resources.clone())
        .unwrap();

    let session = crate::git::test_session();
    git(&source, &["init", "-b", "main"]);
    let config = source.join("openspec/config.yml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let create = |command: &str, target: &str| {
        create_change_in_project(
            &session,
            &resources,
            &changes,
            &project,
            &source,
            command.to_owned().into(),
            CreateChangeInput {
                title: "Config yml".into(),
                description: "Config yml description".into(),
                destination_ref: Some(target.into()),
                ..Default::default()
            },
            None,
        )
    };

    let retired = "schema: sdable-schema-v3\n";
    std::fs::write(&config, retired).unwrap();
    git(&source, &["add", "openspec/config.yml"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "Retired workflow",
        ],
    );
    let retired_target = git(&source, &["rev-parse", "HEAD"]);
    let failure = create("retired", &retired_target).unwrap_err();
    assert!(format!("{failure:?}").contains("Sdable workflow sdable-schema-v3 is unavailable"));
    assert_eq!(std::fs::read_to_string(&config).unwrap(), retired);

    let formal = "schema: sdable-schema-v1\n";
    std::fs::write(&config, formal).unwrap();
    git(&source, &["add", "openspec/config.yml"]);
    git(
        &source,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "-m",
            "Formal workflow",
        ],
    );
    let target = git(&source, &["rev-parse", "HEAD"]);
    let draft = create("formal", &target).unwrap();
    assert_eq!(draft.stage, Stage::Draft);
    let pin = crate::commands::context_governance::creation_pin(
        &session,
        &source,
        &changes,
        &project,
        Some(&draft.id),
    )
    .unwrap()
    .unwrap();
    assert_eq!(
        pin,
        sdable_core::openspec::formal_package_pin(&resources)
            .unwrap()
            .as_bytes()
    );
    assert_eq!(std::fs::read_to_string(&config).unwrap(), formal);
}
