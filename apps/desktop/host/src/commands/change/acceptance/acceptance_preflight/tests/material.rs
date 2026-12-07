#![cfg(test)]
use super::*;
use crate::commands::acceptance_and_worktree::presented_basis_for_plan;
use crate::commands::definition_materials::test_git;
use crate::git as git_material;
use sdable_core::authority::FrozenDefinition;

#[test]
fn production_destination_qualification_reads_git_changes_without_lifecycle_writes() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path();
    git(path, &["init", "-b", "main"]);
    fs::write(path.join("material"), "original").unwrap();
    commit(path);
    let initial = test_git().observe(path).unwrap();
    let frozen = FrozenDefinition {
        revision: 1,
        destination_ref: "main".into(),
        destination_head: initial.head.clone().unwrap(),
        semantic_fingerprint: "semantic".into(),
        spec_keys: vec![],
        requirement_keys: vec![],
        principle_keys: vec![],
    };
    let read = || destination_blockers(&frozen.destination_ref, &test_git().observe(path).unwrap());
    assert!(read().is_empty());
    fs::write(path.join("untracked"), "new").unwrap();
    assert_eq!(read(), vec![B::DestinationDirty]);
    fs::remove_file(path.join("untracked")).unwrap();
    fs::write(path.join("material"), "changed").unwrap();
    assert_eq!(read(), vec![B::DestinationDirty]);
    git(path, &["checkout", "--", "material"]);
    git(path, &["checkout", "-b", "other"]);
    assert_eq!(read(), vec![B::DestinationNotCheckedOut]);
    git(path, &["checkout", "main"]);
    fs::write(path.join("material"), "advanced").unwrap();
    commit(path);
    assert!(read().is_empty());
    assert!(
        destination_basis_changes(
            &test_git(),
            path,
            &frozen,
            &test_git().observe(path).unwrap(),
            initial.head.as_deref()
        )
        .unwrap()
        .is_some()
    );
    let head = test_git().observe(path).unwrap().head;
    assert!(
        destination_blockers(&frozen.destination_ref, &test_git().observe(path).unwrap(),)
            .is_empty()
    );
    assert_eq!(head, test_git().observe(path).unwrap().head);
    git(
        path,
        &[
            "checkout",
            "-b",
            "conflicting",
            initial.head.as_deref().unwrap(),
        ],
    );
    fs::write(path.join("material"), "other change").unwrap();
    commit(path);
    git(path, &["checkout", "main"]);
    let merge = Command::new("git")
        .arg("-C")
        .arg(path)
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "merge",
            "conflicting",
        ])
        .output()
        .unwrap();
    assert!(!merge.status.success());
    let conflict = read();
    assert!(conflict.contains(&B::DestinationConflict));
    assert!(conflict.contains(&B::DestinationDirty));
}

#[test]
fn qualification_query_failure_preserves_git_source_error() {
    let folder = tempfile::tempdir().unwrap();
    let frozen = FrozenDefinition {
        revision: 1,
        destination_ref: "main".into(),
        destination_head: "missing".into(),
        semantic_fingerprint: "semantic".into(),
        spec_keys: vec![],
        requirement_keys: vec![],
        principle_keys: vec![],
    };
    let valid = tempfile::tempdir().unwrap();
    git(valid.path(), &["init", "-b", "main"]);
    let observation = test_git().observe(valid.path()).unwrap();
    let error = destination_basis_changes(
        &test_git(),
        folder.path(),
        &frozen,
        &observation,
        Some("missing"),
    )
    .unwrap_err();
    assert!(
        error
            .find_source::<git_material::GitMaterialError>()
            .is_some()
    );
}

#[test]
fn current_candidate_is_admitted_despite_different_first_frozen_semantics() {
    let fixture = QualificationFixture::with_current_spec(true);
    let record = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    let frozen = record.frozen_definition.clone().unwrap();
    let workspace = verified_change_workspace(&test_git(), &fixture.source, &record).unwrap();
    let current_semantic = sdable_core::principle::basis_fingerprint(
        &sdable_core::openspec::OpenSpecCatalog::read_baseline(&workspace.path)
            .unwrap()
            .physical_fingerprint(),
        &[],
    );
    assert_ne!(current_semantic, frozen.semantic_fingerprint);
    let qualification = fixture.read();
    assert!(qualification.eligible, "{:?}", qualification.blockers);
    let current = fixture
        .controller
        .current_review_input(
            &fixture.project,
            &fixture.change,
            &fixture.presented.candidate_basis,
        )
        .unwrap();
    fixture
        .controller
        .seed_change_domains_for_test(
            &fixture.project,
            &fixture.change,
            &[],
            &[],
            |authority, work| {
                let presented = presented_basis_for_plan(
                    authority,
                    &work.actions, &work.evidence, &work.candidates,
                    &fixture.change,
                    qualification.revision,
                    qualification.acceptance_basis.as_deref().unwrap(),
                    &current,
                )?;
                assert_eq!(presented, fixture.presented);
                Ok(())
            },
        )
        .unwrap();
    let after = fixture
        .controller
        .authority
        .read_owned(&fixture.project, |authority| {
            authority
                .change(&fixture.project, &fixture.change)
                .map_err(ErrorInput::from)
        })
        .unwrap();
    assert_eq!(after.frozen_definition, Some(frozen));
}
