#![cfg(test)]
use super::*;
use sdable_core::authority::{DefinitionDocuments, DefinitionSpecDocument};
use std::{fs, path::PathBuf, process::Command};

fn documents(capabilities: &[&str]) -> DefinitionDocuments {
    DefinitionDocuments {
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "## Why\n\nTrial archive.\n".into(),
        design: "## Decisions\n\nUse the isolated archive.\n".into(),
        tasks: "## 1. Verify\n\n- [ ] 1.1 Verify.\n".into(),
        specs: capabilities
            .iter()
            .map(|capability| DefinitionSpecDocument {
                capability: (*capability).into(),
                content: String::new(),
            })
            .collect(),
    }
}

fn git(root: &std::path::Path, args: &[&str]) -> String {
    let result = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .expect("git runs");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap().trim().into()
}

fn runtime() -> (PathBuf, PathBuf) {
    (
        PathBuf::from(std::env::var_os("SDABLE_TEST_RESOURCES").expect("SDABLE_TEST_RESOURCES")),
        PathBuf::from(std::env::var_os("SDABLE_TEST_NODE").expect("SDABLE_TEST_NODE")),
    )
}

fn executor() -> std::sync::Arc<dyn CommandExecutor> {
    crate::control_plane::process::command_executor()
}

fn repository(with_context: bool) -> (tempfile::TempDir, String) {
    let root = tempfile::tempdir().expect("test repository");
    git(root.path(), &["init", "-b", "main"]);
    git(root.path(), &["config", "user.name", "Trial archive test"]);
    git(
        root.path(),
        &["config", "user.email", "trial-archive@example.invalid"],
    );
    fs::write(root.path().join(".gitignore"), ".sdable/\n").unwrap();
    fs::create_dir_all(root.path().join("openspec/specs/current")).unwrap();
    fs::write(
        root.path().join("openspec/config.yaml"),
        "schema: sdable-schema-v1\n",
    )
    .unwrap();
    fs::write(
        root.path().join("openspec/specs/current/spec.md"),
        "# Current\n\n## Purpose\n\nCurrent material for the trial archive.\n\n## Requirements\n\n### Requirement: Base promise\n\nThe system SHALL keep the base promise.\n\n#### Scenario: Base\n\n- **WHEN** the trial runs\n- **THEN** the base promise holds\n",
    )
    .unwrap();
    if with_context {
        fs::write(
            root.path().join("openspec/specs/current/context.yaml"),
            "name: current\nowns: Current material\nboundary: Trial archive test\n",
        )
        .unwrap();
    }
    git(root.path(), &["add", "openspec", ".gitignore"]);
    git(root.path(), &["commit", "-m", "base material"]);
    let commit = git(root.path(), &["rev-parse", "HEAD"]);
    (root, commit)
}

fn create_change(
    executor: &dyn CommandExecutor,
    root: &std::path::Path,
    resources: &std::path::Path,
    node: &std::path::Path,
    name: &str,
) {
    sdable_core::openspec::create_openspec_change(
        executor,
        root,
        resources,
        Some(node),
        name,
        "Trial archive",
        "Trial archive",
    )
    .unwrap();
}

fn write_change(root: &std::path::Path, name: &str, capability: &str, delta: &str) {
    let change = root.join("openspec/changes").join(name);
    fs::create_dir_all(change.join("specs").join(capability)).unwrap();
    fs::write(
        change.join("proposal.md"),
        "## Why\n\nProve the trial archive.\n\n## What Changes\n\n- Change a promise.\n",
    )
    .unwrap();
    fs::write(
        change.join("design.md"),
        "## Decisions\n\nUse the trial archive.\n",
    )
    .unwrap();
    fs::write(
        change.join("tasks.md"),
        "## 1. Verify\n\n- [ ] 1.1 Verify.\n",
    )
    .unwrap();
    fs::write(change.join("specs").join(capability).join("spec.md"), delta).unwrap();
}

fn write_context_only_change(root: &std::path::Path, name: &str) {
    let change = root.join("openspec/changes").join(name);
    fs::create_dir_all(&change).unwrap();
    fs::write(
        change.join("proposal.md"),
        "## Why\n\nDeclare a Context.\n\n## What Changes\n\n- Add a declaration.\n",
    )
    .unwrap();
    fs::write(change.join("design.md"), "## Decisions\n\nDeclare only.\n").unwrap();
    fs::write(
        change.join("tasks.md"),
        "## 1. Verify\n\n- [ ] 1.1 Verify.\n",
    )
    .unwrap();
    let metadata = change.join(".openspec.yaml");
    let mut contents = fs::read_to_string(&metadata).unwrap_or_default();
    if !contents.contains("skip_specs:") {
        contents.push_str("skip_specs: true\n");
    }
    fs::write(metadata, contents).unwrap();
}

fn write_context_declaration(root: &std::path::Path, id: &str, content: &str) {
    let path = root.join("openspec/specs").join(id).join("context.yaml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn ready_change(name: &str, capabilities: &[&str]) -> ChangeRecord {
    serde_json::from_value(serde_json::json!({
        "id": "change:ready-trial",
        "projectId": "project:ready-trial",
        "title": "Ready trial",
        "stage": "Running",
        "revision": 2,
        "attemptId": "attempt:ready-trial",
        "description": "Ready trial",
        "openSpecChangeName": name,
        "definitionDocuments": documents(capabilities),
        "workspace": {"id": "attempt:ready-trial", "state": "active", "baseHead": null}
    }))
    .unwrap()
}

fn trial_index() -> PathBuf {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    std::env::temp_dir().join(format!(
        "sdable-ready-trial-{}-{}.index",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ))
}

fn target_commit(root: &std::path::Path, body: &str) -> String {
    let target = tempfile::tempdir().unwrap();
    git(
        root,
        &[
            "worktree",
            "add",
            "-b",
            "target",
            target.path().to_str().unwrap(),
            "HEAD",
        ],
    );
    let spec = target.path().join("openspec/specs/current/spec.md");
    let source = fs::read_to_string(&spec).unwrap();
    fs::write(&spec, source.replace("keep the base promise", body)).unwrap();
    git(target.path(), &["add", "openspec"]);
    git(target.path(), &["commit", "-m", "target material"]);
    let commit = git(root, &["rev-parse", "target"]);
    git(
        root,
        &["worktree", "remove", target.path().to_str().unwrap()],
    );
    commit
}

#[test]
fn spec_delta_presence_comes_from_documents_not_a_parallel_switch() {
    assert!(!has_spec_delta(&documents(&[])));
    assert!(has_spec_delta(&documents(&["current"])));
    assert!(!has_material_delta(&documents(&[])));
    let mut declared = documents(&[]);
    declared
        .contexts
        .push(sdable_core::authority::DefinitionContextDocument {
            context: "current".into(),
            content: "name: current\nowns: output\nboundary: test\n".into(),
        });
    assert!(!has_spec_delta(&declared));
    assert!(has_material_delta(&declared));

    let mut external = documents(&[]);
    external
        .files
        .push(sdable_core::authority::DefinitionFileDocument {
            path: "review.md".into(),
            content: "review\n".into(),
        });
    assert!(!has_spec_delta(&external));
    assert!(!has_material_delta(&external));
    external
        .files
        .push(sdable_core::authority::DefinitionFileDocument {
            path: "specs/custom/spec.md".into(),
            content: "## ADDED Requirements\n".into(),
        });
    assert!(has_spec_delta(&external));
    assert_eq!(spec_capabilities(&external), vec!["custom".to_owned()]);
}

#[test]
fn read_back_requires_the_submitted_context_declaration() {
    let root = tempfile::tempdir().unwrap();
    let declaration = root.path().join("openspec/specs/tools/context.yaml");
    fs::create_dir_all(declaration.parent().unwrap()).unwrap();
    fs::write(&declaration, "name: Tools\nowns: work\nboundary: test\n").unwrap();
    let submitted = vec![sdable_core::authority::DefinitionContextDocument {
        context: "tools".into(),
        content: "name: Tools\nowns: work\nboundary: test\n".into(),
    }];
    read_back_contexts(root.path(), &submitted).unwrap();

    fs::write(&declaration, "name: Tools\nowns: work\nboundary: changed\n").unwrap();
    let error = read_back_contexts(root.path(), &submitted).unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("openspec/specs/tools/context.yaml"),
        "{}",
        error.as_error()
    );

    fs::remove_file(&declaration).unwrap();
    let error = read_back_contexts(root.path(), &submitted).unwrap_err();
    assert!(
        error.as_error().to_string().contains("missing"),
        "{}",
        error.as_error()
    );
}

#[test]
fn read_back_requires_the_archived_spec_to_be_present_and_nonempty() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join(".sdable")).unwrap();
    let unrelated = root.path().join("openspec/specs/unrelated/spec.md");
    fs::create_dir_all(unrelated.parent().unwrap()).unwrap();
    fs::write(unrelated, [0xff]).unwrap();
    let spec = root.path().join("openspec/specs/current/spec.md");
    fs::create_dir_all(spec.parent().unwrap()).unwrap();
    fs::write(&spec, "# Current\n\n### Requirement: Current promise\n").unwrap();
    read_back_specs(root.path(), &["current".into()]).unwrap();

    fs::write(&spec, "   \n").unwrap();
    let error = read_back_specs(root.path(), &["current".into()]).unwrap_err();
    assert!(
        error.as_error().to_string().contains("empty"),
        "{}",
        error.as_error()
    );

    fs::remove_file(&spec).unwrap();
    let error = read_back_specs(root.path(), &["current".into()]).unwrap_err();
    assert!(
        error.as_error().to_string().contains("missing"),
        "{}",
        error.as_error()
    );

    let error = read_back_specs(root.path(), &["retired/new-thing".into()]).unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("openspec/specs/retired/new-thing/spec.md"),
        "{}",
        error.as_error()
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn trial_archive_reads_the_archived_spec_and_rejects_an_owner_without_context() {
    let (resources, node) = runtime();
    let executor = executor();
    let (root, _) = repository(true);
    let name = "trial-success";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    write_change(
        root.path(),
        name,
        "current",
        "## ADDED Requirements\n\n### Requirement: Current promise\n\nThe system SHALL keep the current promise.\n\n#### Scenario: Current\n\n- **WHEN** the trial runs\n- **THEN** the current promise holds\n",
    );
    archive_and_read_back(
        executor.as_ref(),
        root.path(),
        &resources,
        Some(&node),
        name,
        &["current".into()],
        &[],
    )
    .expect("a current capability with a Context declaration archives");
    let spec = fs::read_to_string(root.path().join("openspec/specs/current/spec.md")).unwrap();
    assert!(spec.contains("Current promise"), "{spec}");
    assert!(!root.path().join("openspec/changes").join(name).exists());

    let (retired, _) = repository(true);
    let name = "trial-retired";
    create_change(executor.as_ref(), retired.path(), &resources, &node, name);
    write_change(
        retired.path(),
        name,
        "retired/new-thing",
        "## ADDED Requirements\n\n### Requirement: Retired promise\n\nThe system SHALL keep the retired promise.\n\n#### Scenario: Retired\n\n- **WHEN** the trial runs\n- **THEN** the retired promise holds\n",
    );
    let error = archive_and_read_back(
        executor.as_ref(),
        retired.path(),
        &resources,
        Some(&node),
        name,
        &["retired/new-thing".into()],
        &[],
    )
    .expect_err("a capability without a Context declaration must be rejected");
    assert!(
        error.as_error().to_string().contains("retired"),
        "{}",
        error.as_error()
    );
    assert!(
        retired
            .path()
            .join("openspec/specs/retired/new-thing/spec.md")
            .exists(),
        "the trial archive keeps the generated capability path visible in its isolated material"
    );
    assert!(!retired.path().join("openspec/changes").join(name).exists());
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_trial_archives_the_candidate_and_merges_with_the_exact_target() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, base) = repository(true);
    let name = "ready-trial-success";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    write_change(
        root.path(),
        name,
        "current",
        "## ADDED Requirements\n\n### Requirement: Candidate promise\n\nThe system SHALL keep the candidate promise.\n\n#### Scenario: Candidate\n\n- **WHEN** Ready forms\n- **THEN** the candidate promise holds\n",
    );
    let change = ready_change(name, &["current"]);
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &base,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-success",
    })
    .expect("the candidate archives and merges with the exact target");
    let spec = fs::read_to_string(root.path().join("openspec/specs/current/spec.md")).unwrap();
    assert!(
        !spec.contains("Candidate promise"),
        "the trial archive must not change the Candidate workspace: {spec}"
    );
    assert!(
        root.path().join("openspec/changes").join(name).exists(),
        "the Candidate workspace keeps its active Change"
    );
    assert!(
        !root
            .path()
            .join(".sdable/worktree/ready-trial-success")
            .exists(),
        "the isolated trial workspace is removed"
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_trial_reports_the_conflicting_target_path() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, _) = repository(true);
    let target = target_commit(root.path(), "keep the target promise");
    let name = "ready-trial-conflict";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    write_change(
        root.path(),
        name,
        "current",
        "## MODIFIED Requirements\n\n### Requirement: Base promise\n\nThe system SHALL keep the candidate promise.\n\n#### Scenario: Base\n\n- **WHEN** the trial runs\n- **THEN** the candidate promise holds\n",
    );
    let change = ready_change(name, &["current"]);
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    let error = trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &target,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-conflict",
    })
    .expect_err("the trial merge must report the conflicting target path");
    let message = error.as_error().to_string();
    assert!(message.contains("conflict"), "{message}");
    assert!(
        message.contains("openspec/specs/current/spec.md"),
        "{message}"
    );
    assert!(
        !root
            .path()
            .join(".sdable/worktree/ready-trial-conflict")
            .exists(),
        "a conflicting trial removes its isolated workspace"
    );
    assert!(root.path().join("openspec/changes").join(name).exists());
    // The test uses the source checkout as the Candidate workspace, so the trial worktree is
    // nested under it. Remove the empty boundary before a second trial, as production keeps the
    // Candidate workspace and the trial workspace as siblings.
    let _ = fs::remove_dir_all(root.path().join(".sdable"));

    write_change(
        root.path(),
        name,
        "current",
        "## ADDED Requirements\n\n### Requirement: Corrected promise\n\nThe system SHALL keep the corrected promise.\n\n#### Scenario: Corrected\n\n- **WHEN** the worker corrects the delta\n- **THEN** the trial archive succeeds\n",
    );
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &target,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-conflict",
    })
    .expect("a corrected delta can request Ready again");
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_trial_accepts_a_non_conflicting_target_advance() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, _) = repository(true);
    let target = tempfile::tempdir().unwrap();
    git(
        root.path(),
        &[
            "worktree",
            "add",
            "-b",
            "advanced",
            target.path().to_str().unwrap(),
            "HEAD",
        ],
    );
    fs::write(target.path().join("README.md"), "# Advanced target\n").unwrap();
    git(target.path(), &["add", "README.md"]);
    git(target.path(), &["commit", "-m", "advance target"]);
    let destination = git(root.path(), &["rev-parse", "advanced"]);
    git(
        root.path(),
        &["worktree", "remove", target.path().to_str().unwrap()],
    );
    let name = "ready-trial-advanced";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    write_change(
        root.path(),
        name,
        "current",
        "## ADDED Requirements\n\n### Requirement: Advanced promise\n\nThe system SHALL keep the advanced promise.\n\n#### Scenario: Advanced\n\n- **WHEN** the target advances\n- **THEN** the trial merge stays readable\n",
    );
    let change = ready_change(name, &["current"]);
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &destination,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-advanced",
    })
    .expect("a non-conflicting target advance merges and reads back");
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_checks_fixed_governance_without_archiving_when_no_spec_delta() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, base) = repository(true);
    let name = "ready-trial-no-delta";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    let change = ready_change(name, &[]);
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    let trial = ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &base,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-no-delta",
    };
    trial_ready(&trial).expect("no Spec delta needs no archive");
    assert!(
        !root
            .path()
            .join(".sdable/worktree/ready-trial-no-delta")
            .exists()
    );
    assert!(!index.exists());
    fs::write(
        root.path().join("openspec/config.yaml"),
        "schema: spec-driven\n",
    )
    .unwrap();
    write_context_declaration(
        root.path(),
        "current",
        "name: Current\nowns: current spec\nboundary: fixture\noutgoing:\n- to: missing\n  contract: dependency\n",
    );
    let error = trial_ready(&trial).unwrap_err();
    let diagnostic = error.find_source::<ContextDiagnostic>().unwrap();
    assert!(
        diagnostic.message.contains("current -> missing"),
        "{diagnostic:?}"
    );
    let peer = root.path().join("openspec/specs/missing/spec.md");
    fs::create_dir_all(peer.parent().unwrap()).unwrap();
    fs::write(&peer, "# Peer capability\n\n## Purpose\n\nRecord a valid peer capability.\n\n## Requirements\n\n### Requirement: Peer marker\n\nThe peer SHALL retain its marker.\n\n#### Scenario: Peer marker\n\n- **WHEN** the peer is read\n- **THEN** its marker is present\n").unwrap();
    let error = trial_ready(&trial).unwrap_err();
    let diagnostic = error.find_source::<ContextDiagnostic>().unwrap();
    assert!(
        diagnostic.message.contains("current -> missing"),
        "{diagnostic:?}"
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_trial_publishes_a_context_declaration_without_a_spec_delta() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, base) = repository(true);
    let name = "ready-trial-context";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    write_context_only_change(root.path(), name);
    let declaration = "name: Reviews\nowns: review cycles\nboundary: isolated review material\n";
    write_context_declaration(root.path(), "reviews", declaration);
    let mut change = ready_change(name, &[]);
    change.definition_documents.as_mut().unwrap().contexts.push(
        sdable_core::authority::DefinitionContextDocument {
            context: "reviews".into(),
            content: declaration.into(),
        },
    );
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &base,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-context",
    })
    .expect("a Context-only plan archives, merges and read back its declaration");
    assert!(
        root.path().join("openspec/changes").join(name).exists(),
        "the Candidate workspace keeps its active Change"
    );
    assert!(
        !root
            .path()
            .join(".sdable/worktree/ready-trial-context")
            .exists(),
        "the isolated trial workspace is removed"
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_trial_rejects_a_candidate_declaration_that_differs_from_the_frozen_version() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, base) = repository(true);
    let name = "ready-trial-context-drift";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    write_context_only_change(root.path(), name);
    write_context_declaration(
        root.path(),
        "reviews",
        "name: Reviews\nowns: changed in the workspace\nboundary: drift\n",
    );
    let mut change = ready_change(name, &[]);
    change.definition_documents.as_mut().unwrap().contexts.push(
        sdable_core::authority::DefinitionContextDocument {
            context: "reviews".into(),
            content: "name: Reviews\nowns: frozen declaration\nboundary: exact\n".into(),
        },
    );
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    let error = trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &base,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-context-drift",
    })
    .expect_err("a candidate declaration that differs from the frozen version must be rejected");
    assert!(
        error
            .as_error()
            .to_string()
            .contains("openspec/specs/reviews/context.yaml"),
        "{}",
        error.as_error()
    );
    assert!(
        !root
            .path()
            .join(".sdable/worktree/ready-trial-context-drift")
            .exists(),
        "the rejected trial removes its isolated workspace"
    );
}

#[test]
#[ignore = "requires packaged OpenSpec runtime and explicit Node"]
fn ready_trial_archives_a_new_context_and_its_first_spec_together() {
    let (resources, node) = runtime();
    let executor = executor();
    let git_session = crate::git::test_session();
    let (root, base) = repository(true);
    let name = "ready-trial-context-spec";
    create_change(executor.as_ref(), root.path(), &resources, &node, name);
    let capability = "initiative-plan/reviews";
    write_change(
        root.path(),
        name,
        capability,
        "## ADDED Requirements\n\n### Requirement: Review promise\n\nThe system SHALL review the initiative plan.\n\n#### Scenario: Review\n\n- **WHEN** a review is requested\n- **THEN** the review promise holds\n",
    );
    let declaration =
        "name: Initiative plan\nowns: plan reviews\nboundary: first capability in this Context\n";
    write_context_declaration(root.path(), "initiative-plan", declaration);
    let mut change = ready_change(name, &[capability]);
    change.definition_documents.as_mut().unwrap().contexts.push(
        sdable_core::authority::DefinitionContextDocument {
            context: "initiative-plan".into(),
            content: declaration.into(),
        },
    );
    let fingerprint = git_session.material_fingerprint(root.path()).unwrap();
    let index = trial_index();
    trial_ready(&ReadyTrial {
        git: &git_session,
        executor: executor.as_ref(),
        source: root.path(),
        workspace: root.path(),
        change: &change,
        resource_dir: &resources,
        node: Some(&node),
        destination_head: &base,
        expected_fingerprint: &fingerprint,
        temporary_index: &index,
        id: "ready-trial-context-spec",
    })
    .expect("a new Context and its first Spec archive in the same trial");
    assert!(
        !root
            .path()
            .join("openspec/specs/initiative-plan/spec.md")
            .exists(),
        "the trial must not change the Candidate workspace"
    );
    assert!(root.path().join("openspec/changes").join(name).exists());
}
