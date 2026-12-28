#![cfg(test)]
use super::super::acceptance_preflight::tests::QualificationFixture;
use super::*;
use crate::commands::definition_materials::test_git;
use std::{fs, path::Path, process::Command};
fn git(path: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().into()
}
fn commit(path: &Path) {
    git(path, &["add", "."]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "-m",
            "material",
        ],
    );
}
fn immutable_work(f: &QualificationFixture) -> serde_json::Value {
    let work = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .read_fixture_domains(
                    &f.project,
                    &sdable_core::work_storage::FixtureSelection::Change(f.change.clone()),
                )
                .map_err(ErrorInput::from)
        })
        .unwrap();
    serde_json::json!({"candidates": work.candidates, "evidence": work.evidence})
}
fn node_command() -> Result<PathBuf, ErrorInput> {
    let output = Command::new("which").arg("node").output()?;
    if !output.status.success() {
        return Err("test Node runtime is unavailable".into());
    }
    Ok(PathBuf::from(
        String::from_utf8(output.stdout)
            .map_err(ErrorInput::from)?
            .trim(),
    ))
}
fn run(
    f: &QualificationFixture,
    change: &sdable_core::authority::ChangeRecord,
    id: &str,
    resource: &Path,
) -> Result<(AcceptPreparation, Option<PreparedAccept>), ErrorInput> {
    let workspace = verified_change_workspace(&test_git(), &f.source, change)?;
    let parent = test_git()
        .resolve_ref(&f.source, "HEAD")
        .map_err(ErrorInput::source)?;
    let node = change
        .definition_documents
        .as_ref()
        .map(|_| node_command())
        .transpose()?;
    prepare_material(
        &PreparationMaterialContext {
            executor: crate::control_plane::process::command_executor().as_ref(),
            git: &test_git(),
            source: &f.source,
            workspace: &workspace,
            change,
            resource_dir: resource,
            node: node.as_deref(),
            temporary_index: &f._root.path().join(format!("{id}.index")),
            id,
            basis: &f.presented.candidate_basis,
            final_commit_message: "fix: test\n\nSdable-Accept: change:test\n",
            parent: &parent,
            destination_ref: "main",
            current_spec_paths: &[],
        },
        || Ok(()),
        |_| Ok(()),
    )
}
#[test]
fn preparation_preserves_original_material_on_success_conflict_and_archive_failure() {
    let f = QualificationFixture::new();
    let original_work = immutable_work(&f);
    let change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace = verified_change_workspace(&test_git(), &f.source, &change).unwrap();
    fs::write(
        workspace.path.join("candidate-only"),
        "uncommitted candidate bytes",
    )
    .unwrap();
    fs::write(f.source.join("target-only"), "new target bytes").unwrap();
    commit(&f.source);
    let fingerprint = test_git().material_fingerprint(&workspace.path).unwrap();
    let mut target = test_git().observe(&f.source).unwrap();
    let external_heads = target
        .refs
        .iter()
        .map(|name| {
            (
                name.clone(),
                test_git().resolve_ref(&f.source, name).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let (response, prepared) = run(&f, &change, "accept-success", f._root.path()).unwrap();
    assert!(response.conflicts.is_empty());
    let prepared = prepared.unwrap();
    let owned_branch = crate::git::workspace_branch(&prepared.id).unwrap();
    let owned_path = crate::git::workspace_path(&f.source, &prepared.id).unwrap();
    assert_eq!(
        test_git().observe(&owned_path).unwrap().branch.as_ref(),
        Some(&owned_branch)
    );
    assert!(!target.refs.contains(&owned_branch));
    target.refs.push(owned_branch);
    target.refs.sort();
    for (name, head) in external_heads {
        assert_eq!(test_git().resolve_ref(&f.source, &name).unwrap(), head);
    }
    let head = super::super::acceptance_prepared_execution::prepared_commit(
        &test_git(),
        &f.source,
        &prepared.integration,
    )
    .unwrap();
    assert_eq!(
        git(&f.source, &["show", &format!("{head}:candidate-only")]),
        "uncommitted candidate bytes"
    );
    assert_eq!(
        git(&f.source, &["show", &format!("{head}:target-only")]),
        "new target bytes"
    );
    assert_eq!(test_git().observe(&f.source).unwrap(), target);
    assert_eq!(
        test_git().material_fingerprint(&workspace.path).unwrap(),
        fingerprint
    );
    fs::write(workspace.path.join("conflict"), "candidate").unwrap();
    fs::write(f.source.join("conflict"), "target").unwrap();
    commit(&f.source);
    let conflict_fingerprint = test_git().material_fingerprint(&workspace.path).unwrap();
    let target = test_git().observe(&f.source).unwrap();
    let (response, prepared) = run(&f, &change, "accept-conflict", f._root.path()).unwrap();
    assert!(prepared.is_none());
    assert!(response.preparation_id.is_none());
    assert!(response.conflicts.contains(&PathBuf::from("conflict")));
    assert!(
        !crate::git::workspace_path(&f.source, "accept-conflict")
            .unwrap()
            .exists()
    );
    assert_eq!(test_git().observe(&f.source).unwrap(), target);
    assert_eq!(
        test_git().material_fingerprint(&workspace.path).unwrap(),
        conflict_fingerprint
    );
    let mut archive_change = change.clone();
    archive_change.definition_documents = Some(sdable_core::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "materialized".into(),
        specs: vec![],
        design: String::new(),
        tasks: String::new(),
    });
    assert!(
        run(
            &f,
            &archive_change,
            "accept-archive-failure",
            f._root.path()
        )
        .is_err()
    );
    assert!(
        !crate::git::workspace_path(&f.source, "accept-archive-failure")
            .unwrap()
            .exists()
    );
    assert_eq!(test_git().observe(&f.source).unwrap(), target);
    assert_eq!(
        test_git().material_fingerprint(&workspace.path).unwrap(),
        conflict_fingerprint
    );
    assert_eq!(immutable_work(&f), original_work);
    assert_eq!(
        f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .change(&f.project, &f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap(),
        change
    );
}
#[test]
fn formal_v1_preparation_archives_original_side_before_merging_target_spec_scenario() {
    let f = QualificationFixture::new();
    let original_work = immutable_work(&f);
    let mut change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let workspace = verified_change_workspace(&test_git(), &f.source, &change).unwrap();
    let base = "# Example\n\n## Purpose\n\nPreserve identity.\n\n## Requirements\n\n### Requirement: Identity\n\nSystem SHALL retain identity.\n\n#### Scenario: Read\n\n- **WHEN** read\n- **THEN** preserve identity\n\n#### Scenario: Middle\n\n- **WHEN** observing middle material\n- **THEN** keep the middle scenario unchanged\n\n#### Scenario: End\n\n- **WHEN** observing final material\n- **THEN** keep the final scenario unchanged\n";
    fs::write(f.source.join("openspec/specs/example/spec.md"), base).unwrap();
    fs::write(
        f.source.join("openspec/config.yaml"),
        "schema: sdable-schema-v1\n",
    )
    .unwrap();
    fs::write(
        f.source.join("openspec/specs/example/context.yaml"),
        "name: Example\nowns: identity\nboundary: reads identity\n",
    )
    .unwrap();
    commit(&f.source);
    git(&workspace.path, &["merge", "--ff-only", "main"]);
    let name = change.open_spec_change_name.as_deref().unwrap();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
    sdable_core::openspec::create_openspec_change(
        crate::control_plane::process::command_executor().as_ref(),
        &workspace.path,
        &resources,
        Some(&node_command().unwrap()),
        name,
        "Preserve identity",
        "Update read behavior",
    )
    .unwrap();
    let delta = workspace.path.join("openspec/changes").join(name);
    fs::create_dir_all(delta.join("specs/example")).unwrap();
    fs::write(delta.join("proposal.md"), "## Why\n\nPreserve identity.\n\n## What Changes\n\nUpdate read behavior.\n\n## Capabilities\n\n### Modified Capabilities\n- `example`: update read scenario\n\n## Impact\n\nExample only.\n").unwrap();
    fs::write(
        delta.join("tasks.md"),
        "## 1. Work\n- [x] 1.1 Update material\n",
    )
    .unwrap();
    fs::write(
        delta.join("specs/example/spec.md"),
        format!(
            "## MODIFIED Requirements\n\n{}",
            base.split_once("### Requirement:")
                .map(|(_, rest)| format!("### Requirement:{rest}"))
                .unwrap()
                .replace(
                    "- **THEN** preserve identity",
                    "- **THEN** preserve candidate identity"
                )
        ),
    )
    .unwrap();
    change.definition_documents = Some(sdable_core::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "materialized".into(),
        specs: vec![],
        design: String::new(),
        tasks: String::new(),
    });
    fs::write(f.source.join("openspec/specs/example/spec.md"), format!("{base}\n#### Scenario: Target New\n\n- **WHEN** target adds behavior\n- **THEN** preserve target scenario\n")).unwrap();
    commit(&f.source);
    let fingerprint = test_git().material_fingerprint(&workspace.path).unwrap();
    let mut target = test_git().observe(&f.source).unwrap();
    let external_heads = target
        .refs
        .iter()
        .map(|name| {
            (
                name.clone(),
                test_git().resolve_ref(&f.source, name).unwrap(),
            )
        })
        .collect::<Vec<_>>();
    let (response, prepared) = run(&f, &change, "accept-real-archive", &resources).unwrap();
    assert!(response.conflicts.is_empty(), "{:?}", response.conflicts);
    let prepared = prepared.unwrap();
    let owned_branch = crate::git::workspace_branch(&prepared.id).unwrap();
    let owned_path = crate::git::workspace_path(&f.source, &prepared.id).unwrap();
    assert_eq!(
        test_git().observe(&owned_path).unwrap().branch.as_ref(),
        Some(&owned_branch)
    );
    assert!(!target.refs.contains(&owned_branch));
    target.refs.push(owned_branch);
    target.refs.sort();
    for (name, head) in external_heads {
        assert_eq!(test_git().resolve_ref(&f.source, &name).unwrap(), head);
    }
    let head = super::super::acceptance_prepared_execution::prepared_commit(
        &test_git(),
        &f.source,
        &prepared.integration,
    )
    .unwrap();
    let final_spec = git(
        &f.source,
        &["show", &format!("{head}:openspec/specs/example/spec.md")],
    );
    assert!(final_spec.contains("preserve candidate identity"));
    assert!(final_spec.contains("#### Scenario: Target New"));
    assert!(
        !git(&f.source, &["ls-tree", "-r", "--name-only", &head])
            .contains(&format!("openspec/changes/{name}/"))
    );
    assert_eq!(test_git().observe(&f.source).unwrap(), target);
    assert_eq!(
        test_git().material_fingerprint(&workspace.path).unwrap(),
        fingerprint
    );
    assert_eq!(immutable_work(&f), original_work);
}

#[test]
fn unconfirmed_install_retains_its_original_preparation_instead_of_guessing_cleanup_head() {
    struct FailSecondReset(std::sync::atomic::AtomicUsize);
    impl sdable_core::command_execution::CommandExecutor for FailSecondReset {
        fn output(
            &self,
            command: std::process::Command,
            input: Option<Vec<u8>>,
            timeout: std::time::Duration,
            lease: Box<dyn Send>,
        ) -> Result<std::process::Output, ErrorInput> {
            if command.get_args().any(|arg| arg == "reset")
                && self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1
            {
                return Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied).into());
            }
            crate::control_plane::process::command_executor().output(command, input, timeout, lease)
        }
    }
    let f = QualificationFixture::new();
    let change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let original = immutable_work(&f);
    let workspace = verified_change_workspace(&test_git(), &f.source, &change).unwrap();
    let parent = test_git().resolve_ref(&f.source, "HEAD").unwrap();
    let failing = test_git().with_executor(std::sync::Arc::new(FailSecondReset(
        std::sync::atomic::AtomicUsize::new(0),
    )));
    let mut retained = None;
    let result = prepare_material(
        &PreparationMaterialContext {
            executor: crate::control_plane::process::command_executor().as_ref(),
            git: &failing,
            source: &f.source,
            workspace: &workspace,
            change: &change,
            resource_dir: f._root.path(),
            node: None,
            temporary_index: &f._root.path().join("unconfirmed-install.index"),
            id: "unconfirmed-install",
            basis: "presented",
            final_commit_message: "fix: test\n\nSdable-Accept: change:test\n",
            parent: &parent,
            destination_ref: "main",
            current_spec_paths: &[],
        },
        || Ok(()),
        |cleanup| {
            retained = cleanup;
            Ok(())
        },
    );
    let error = result.err().expect("install result must remain a failure");
    assert!(error.find_source::<std::io::Error>().is_some());
    let retained = retained.expect("original preparation cleanup obligation");
    assert_eq!(retained.id, "unconfirmed-install");
    assert!(retained.commit.is_none());
    let path = crate::git::workspace_path(&f.source, &retained.id).unwrap();
    assert!(path.is_dir());
    assert!(retained.remove(&test_git(), &f.source).is_err());
    assert!(path.is_dir());
    assert_eq!(immutable_work(&f), original);
    assert_eq!(test_git().resolve_ref(&f.source, "HEAD").unwrap(), parent);
}

fn prepare_local_context_workspace(f: &QualificationFixture) -> crate::git::VerifiedWorkspace {
    let workspace = verified_change_workspace(
        &test_git(),
        &f.source,
        &f.controller
            .authority
            .read_owned(&f.project, |authority| {
                authority
                    .change(&f.project, &f.change)
                    .map_err(ErrorInput::from)
            })
            .unwrap(),
    )
    .unwrap();
    fs::write(
        f.source.join("openspec/config.yaml"),
        "schema: sdable-schema-v1\n",
    )
    .unwrap();
    fs::create_dir_all(f.source.join("openspec/specs/example")).unwrap();
    fs::write(
        f.source.join("openspec/specs/example/context.yaml"),
        "name: Example\nowns: identity\nboundary: reads identity\n",
    )
    .unwrap();
    commit(&f.source);
    git(&workspace.path, &["merge", "--ff-only", "main"]);
    workspace
}

fn declaration(id: &str, content: &str) -> sdable_core::authority::DefinitionContextDocument {
    sdable_core::authority::DefinitionContextDocument {
        context: id.into(),
        content: content.into(),
    }
}

#[test]
fn accept_preparation_publishes_a_new_context_with_its_first_spec() {
    let f = QualificationFixture::new();
    let workspace = prepare_local_context_workspace(&f);
    let mut change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
    let name = change.open_spec_change_name.as_deref().unwrap();
    sdable_core::openspec::create_openspec_change(
        crate::control_plane::process::command_executor().as_ref(),
        &workspace.path,
        &resources,
        Some(&node_command().unwrap()),
        name,
        "Declare Context",
        "Add the first capability",
    )
    .unwrap();
    let delta = workspace.path.join("openspec/changes").join(name);
    fs::create_dir_all(delta.join("specs/initiative-plan/reviews")).unwrap();
    fs::write(
        delta.join("proposal.md"),
        "## Why\n\nDeclare a Context.\n\n## What Changes\n\nAdd the first capability.\n",
    )
    .unwrap();
    fs::write(
        delta.join("design.md"),
        "## Decisions\n\nDeclare and add.\n",
    )
    .unwrap();
    fs::write(delta.join("tasks.md"), "## 1. Work\n- [x] 1.1 Add\n").unwrap();
    let spec = "## ADDED Requirements\n\n### Requirement: Review promise\n\nThe system SHALL review the plan.\n\n#### Scenario: Review\n- **WHEN** reviewing\n- **THEN** keep the promise\n";
    fs::write(delta.join("specs/initiative-plan/reviews/spec.md"), spec).unwrap();
    let declaration_content =
        "name: Initiative plan\nowns: plan reviews\nboundary: first capability\n";
    let declaration_path = workspace
        .path
        .join("openspec/specs/initiative-plan/context.yaml");
    fs::create_dir_all(declaration_path.parent().unwrap()).unwrap();
    fs::write(&declaration_path, declaration_content).unwrap();
    change.definition_documents = Some(sdable_core::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: vec![declaration("initiative-plan", declaration_content)],
        proposal: "## Why\n\nDeclare a Context.\n".into(),
        specs: vec![sdable_core::authority::DefinitionSpecDocument {
            capability: "initiative-plan/reviews".into(),
            content: spec.into(),
        }],
        design: "## Decisions\n\nDeclare and add.\n".into(),
        tasks: "## 1. Work\n- [x] 1.1 Add\n".into(),
    });
    let (response, prepared) = run(&f, &change, "accept-context-spec", &resources).unwrap();
    assert!(response.conflicts.is_empty(), "{:?}", response.conflicts);
    let prepared = prepared.unwrap();
    let head = super::super::acceptance_prepared_execution::prepared_commit(
        &test_git(),
        &f.source,
        &prepared.integration,
    )
    .unwrap();
    assert_eq!(
        git(
            &f.source,
            &[
                "show",
                &format!("{head}:openspec/specs/initiative-plan/context.yaml")
            ]
        ),
        declaration_content.trim()
    );
    let archived = git(
        &f.source,
        &[
            "show",
            &format!("{head}:openspec/specs/initiative-plan/reviews/spec.md"),
        ],
    );
    assert!(archived.contains("Review promise"), "{archived}");
    let tree = git(&f.source, &["ls-tree", "-r", "--name-only", &head]);
    assert!(
        tree.contains(&format!("openspec/changes/archive/")) && tree.contains(name),
        "{tree}"
    );
    assert!(
        !tree.contains(&format!("openspec/changes/{name}/")),
        "{tree}"
    );
}

#[test]
fn accept_preparation_publishes_a_context_only_candidate() {
    let f = QualificationFixture::new();
    let workspace = prepare_local_context_workspace(&f);
    let mut change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
    let name = change.open_spec_change_name.as_deref().unwrap();
    sdable_core::openspec::create_openspec_change(
        crate::control_plane::process::command_executor().as_ref(),
        &workspace.path,
        &resources,
        Some(&node_command().unwrap()),
        name,
        "Declare Context",
        "Declare only",
    )
    .unwrap();
    let delta = workspace.path.join("openspec/changes").join(name);
    fs::write(
        delta.join("proposal.md"),
        "## Why\n\nDeclare a Context.\n\n## What Changes\n\n- Declare only.\n",
    )
    .unwrap();
    fs::write(delta.join("design.md"), "## Decisions\n\nDeclare only.\n").unwrap();
    fs::write(delta.join("tasks.md"), "## 1. Work\n- [x] 1.1 Declare\n").unwrap();
    let mut metadata = fs::read_to_string(delta.join(".openspec.yaml")).unwrap();
    if !metadata.contains("skip_specs:") {
        metadata.push_str("skip_specs: true\n");
    }
    fs::write(delta.join(".openspec.yaml"), metadata).unwrap();
    let declaration_content =
        "name: Initiative plan\nowns: plan reviews\nboundary: declaration only\n";
    let declaration_path = workspace
        .path
        .join("openspec/specs/initiative-plan/context.yaml");
    fs::create_dir_all(declaration_path.parent().unwrap()).unwrap();
    fs::write(&declaration_path, declaration_content).unwrap();
    change.definition_documents = Some(sdable_core::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: vec![declaration("initiative-plan", declaration_content)],
        proposal: "## Why\n\nDeclare a Context.\n".into(),
        specs: vec![],
        design: "## Decisions\n\nDeclare only.\n".into(),
        tasks: "## 1. Work\n- [x] 1.1 Declare\n".into(),
    });
    let (response, prepared) = run(&f, &change, "accept-context-only", &resources).unwrap();
    assert!(response.conflicts.is_empty(), "{:?}", response.conflicts);
    let prepared = prepared.unwrap();
    let head = super::super::acceptance_prepared_execution::prepared_commit(
        &test_git(),
        &f.source,
        &prepared.integration,
    )
    .unwrap();
    assert_eq!(
        git(
            &f.source,
            &[
                "show",
                &format!("{head}:openspec/specs/initiative-plan/context.yaml")
            ]
        ),
        declaration_content.trim()
    );
    let tree = git(&f.source, &["ls-tree", "-r", "--name-only", &head]);
    assert!(tree.contains(name), "{tree}");
    assert!(
        !tree.contains(&format!("openspec/changes/{name}/")),
        "{tree}"
    );
    assert!(!tree.contains("openspec/specs/initiative-plan/reviews/spec.md"));
}

#[test]
fn accept_preparation_rejects_a_candidate_declaration_that_differs_from_the_frozen_version() {
    let f = QualificationFixture::new();
    let workspace = prepare_local_context_workspace(&f);
    let mut change = f
        .controller
        .authority
        .read_owned(&f.project, |authority| {
            authority
                .change(&f.project, &f.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let resources = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../.runtime");
    let name = change.open_spec_change_name.as_deref().unwrap();
    sdable_core::openspec::create_openspec_change(
        crate::control_plane::process::command_executor().as_ref(),
        &workspace.path,
        &resources,
        Some(&node_command().unwrap()),
        name,
        "Declare Context",
        "Declare only",
    )
    .unwrap();
    let delta = workspace.path.join("openspec/changes").join(name);
    fs::write(delta.join("proposal.md"), "## Why\n\nDeclare.\n").unwrap();
    fs::write(delta.join("design.md"), "## Decisions\n\nDeclare.\n").unwrap();
    fs::write(delta.join("tasks.md"), "## 1. Work\n- [x] 1.1 Declare\n").unwrap();
    let mut metadata = fs::read_to_string(delta.join(".openspec.yaml")).unwrap();
    if !metadata.contains("skip_specs:") {
        metadata.push_str("skip_specs: true\n");
    }
    fs::write(delta.join(".openspec.yaml"), metadata).unwrap();
    let declaration_path = workspace
        .path
        .join("openspec/specs/initiative-plan/context.yaml");
    fs::create_dir_all(declaration_path.parent().unwrap()).unwrap();
    fs::write(
        &declaration_path,
        "name: Initiative plan\nowns: workspace drift\nboundary: drift\n",
    )
    .unwrap();
    change.definition_documents = Some(sdable_core::authority::DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: vec![declaration(
            "initiative-plan",
            "name: Initiative plan\nowns: frozen declaration\nboundary: exact\n",
        )],
        proposal: "## Why\n\nDeclare.\n".into(),
        specs: vec![],
        design: "## Decisions\n\nDeclare.\n".into(),
        tasks: "## 1. Work\n- [x] 1.1 Declare\n".into(),
    });
    let error = match run(&f, &change, "accept-context-drift", &resources) {
        Ok(_) => panic!("a drifted candidate declaration must be rejected"),
        Err(error) => error,
    };
    assert!(
        error
            .as_error()
            .to_string()
            .contains("openspec/specs/initiative-plan/context.yaml"),
        "{}",
        error.as_error()
    );
    assert!(
        !crate::git::workspace_path(&f.source, "accept-context-drift")
            .unwrap()
            .exists(),
        "a rejected preparation removes its isolated workspace"
    );
}
