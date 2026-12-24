#![cfg(test)]
use super::*;
use crate::commands::definition_materials::test_git;
use crate::git as git_material;
use sdable_core::{
    ProjectId,
    authority::{AuthorityStore, CommandId, DefinitionContextDocument, DefinitionDocuments},
};
use std::{fs, process::Command};

pub(crate) fn git(path: &Path, args: &[&str]) -> Vec<u8> {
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
    output.stdout
}

pub(crate) fn commit(path: &Path, file: &str, content: &str) {
    fs::write(path.join(file), content).unwrap();
    git(path, &["add", file]);
    git(
        path,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.test",
            "commit",
            "-m",
            "fixture",
        ],
    );
}

pub(crate) struct Fixture {
    pub(crate) _temp: tempfile::TempDir,
    pub(crate) source: PathBuf,
    pub(crate) change: ChangeRecord,
    pub(crate) workspace: git_material::VerifiedWorkspace,
}

impl Fixture {
    pub(crate) fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let source = temp.path().join("source");
        fs::create_dir(&source).unwrap();
        git(&source, &["init", "-b", "main"]);
        let root = source.join("openspec/changes/projection");
        fs::create_dir_all(root.join("specs/old")).unwrap();
        fs::write(root.join(".openspec.yaml"), "schema: spec-driven\n").unwrap();
        fs::write(root.join("proposal.md"), "original proposal\n").unwrap();
        fs::write(root.join("design.md"), "original design\n").unwrap();
        fs::write(root.join("tasks.md"), "original tasks\n").unwrap();
        fs::write(root.join("specs/old/spec.md"), "original spec\n").unwrap();
        fs::write(source.join("code.rs"), "original code\n").unwrap();
        git(&source, &["add", "."]);
        git(
            &source,
            &[
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.test",
                "commit",
                "-m",
                "base",
            ],
        );
        let mut change = AuthorityStore::default()
            .create_change(
                &ProjectId::from("project".to_owned()),
                CommandId::from("create".to_owned()),
                "Projection".into(),
            )
            .unwrap();
        change.open_spec_change_name = Some("projection".into());
        let head = test_git().resolve_ref(&source, "HEAD").unwrap();
        let workspace = test_git()
            .ensure_workspace_at_commit(
                &source,
                change.workspace.id.as_ref().unwrap().as_str(),
                &head,
                None,
            )
            .unwrap();
        Self {
            _temp: temp,
            source,
            change,
            workspace,
        }
    }

    pub(crate) fn conflict(&self, file: &str) {
        commit(&self.workspace.path, file, "workspace\n");
        commit(&self.source, file, "destination\n");
        let destination = test_git().resolve_ref(&self.source, "HEAD").unwrap();
        assert!(matches!(
            test_git()
                .synchronize_managed_worktree(&self.workspace.path, &destination)
                .unwrap(),
            git_material::ManagedWorktreeSynchronization::Precondition(precondition)
                if precondition.data.kind == git_material::GitPreconditionKind::WorkspaceConflict
        ));
    }

    pub(crate) fn working(&self) -> Result<git_material::VerifiedWorkspace, ErrorInput> {
        super::super::super::workspace_resolution::verified_definition_projection_workspace(
            &test_git(),
            &self.source,
            &self.change,
        )
    }
}

pub(crate) fn documents() -> DefinitionDocuments {
    DefinitionDocuments {
        references: Vec::new(),
        files: Vec::new(),
        contexts: Vec::new(),
        proposal: "confirmed proposal\n".into(),
        design: "confirmed design\n".into(),
        tasks: "confirmed tasks\n".into(),
        specs: vec![],
    }
}

pub(crate) const FIXED_METADATA: &str =
    "schema: spec-driven\ncreated: 2026-10-01\ngoal: Confirmed projection\nskip_specs: true\n";

pub(crate) fn proposal(
    original: Option<BTreeMap<String, String>>,
    metadata: Option<&str>,
) -> sdable_core::authority::definition_revision::DefinitionRevisionProposal {
    serde_json::from_value(serde_json::json!({
        "sourceDocumentsFingerprint": "observed-before-approval",
        "sourceDocumentFiles": original,
        "projectionMetadata": metadata,
        "description": "Confirmed projection",
        "documents": documents(),
        "specImpacts": [],
        "requirements": [],
    }))
    .unwrap()
}

pub(crate) fn git_scene(workspace: &git_material::VerifiedWorkspace) -> Vec<(PathBuf, Vec<u8>)> {
    fn read(path: &Path, files: &mut Vec<(PathBuf, Vec<u8>)>) {
        if path.is_dir() {
            for entry in fs::read_dir(path).unwrap() {
                read(&entry.unwrap().path(), files);
            }
        } else {
            files.push((path.to_path_buf(), fs::read(path).unwrap()));
        }
    }
    let mut files = vec![(
        workspace.git_dir.join("index"),
        fs::read(workspace.git_dir.join("index")).unwrap(),
    )];
    read(&workspace.git_dir.join("rebase-merge"), &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

#[test]
fn code_rebase_conflict_allows_projection_and_preserves_index_and_rebase() {
    let fixture = Fixture::new();
    fixture.conflict("code.rs");
    let workspace = fixture.working().unwrap();
    let scene = git_scene(&workspace);
    let code = fs::read(workspace.path.join("code.rs")).unwrap();
    admit_projection(
        &test_git(),
        &workspace.path,
        &fixture.change,
        false,
        std::iter::empty(),
    )
    .unwrap();
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        &workspace.path,
        fixture._temp.path(),
        None,
        &fixture.change,
        &documents(),
        Some(FIXED_METADATA),
    )
    .unwrap();
    admit_projection(
        &test_git(),
        &workspace.path,
        &fixture.change,
        false,
        std::iter::empty(),
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(
            workspace
                .path
                .join("openspec/changes/projection/proposal.md")
        )
        .unwrap(),
        documents().proposal
    );
    assert_eq!(fs::read(workspace.path.join("code.rs")).unwrap(), code);
    assert_eq!(git_scene(&workspace), scene);
    assert!(
        super::super::super::workspace_resolution::verified_change_workspace(
            &test_git(),
            &fixture.source,
            &fixture.change
        )
        .is_err()
    );
}

#[test]
fn real_plan_conflicts_are_rejected_without_touching_the_scene() {
    for target in ["proposal.md", "specs/old/spec.md", ".openspec.yaml"] {
        let fixture = Fixture::new();
        let relative = format!("openspec/changes/projection/{target}");
        fixture.conflict(&relative);
        let workspace = fixture.working().unwrap();
        let scene = git_scene(&workspace);
        let contents = fs::read(workspace.path.join(&relative)).unwrap();
        let error = admit_projection(
            &test_git(),
            &workspace.path,
            &fixture.change,
            false,
            std::iter::empty(),
        )
        .unwrap_err();
        assert!(error.as_error().to_string().contains(&relative));
        assert_eq!(fs::read(workspace.path.join(relative)).unwrap(), contents);
        assert_eq!(git_scene(&workspace), scene);
    }
}

#[test]
fn an_unowned_detached_workspace_is_rejected() {
    let fixture = Fixture::new();
    git(&fixture.workspace.path, &["checkout", "--detach"]);
    assert!(fixture.working().is_err());
}

#[test]
fn interrupted_projection_accepts_original_or_confirmed_files_and_retries_idempotently() {
    let fixture = Fixture::new();
    fixture.conflict("code.rs");
    let workspace = fixture.working().unwrap();
    let root = workspace.path.join("openspec/changes/projection");
    let original = source_document_files(&workspace.path, &fixture.change).unwrap();
    let docs = documents();
    let proposal = proposal(Some(original), Some(FIXED_METADATA));
    let expected = expected_document_files(&docs, FIXED_METADATA).unwrap();
    struct FailDesign;
    impl super::super::super::definition_materials::DefinitionSteps for FailDesign {
        fn run<T>(
            &self,
            key: &str,
            work: impl FnOnce() -> Result<T, ErrorInput>,
        ) -> Result<T, ErrorInput> {
            if key == "writeDesign" {
                return Err("injected projection interruption".into());
            }
            work()
        }
    }
    let failure = super::super::super::definition_documents::write_definition_documents_with_metadata_and_steps(crate::control_plane::process::command_executor().as_ref(),
        &workspace.path,
        fixture._temp.path(),
        None,
        &fixture.change,
        &docs,
        Some(FIXED_METADATA),
        &FailDesign,
    )
    .unwrap_err();
    assert!(
        failure
            .as_error()
            .to_string()
            .contains("injected projection interruption")
    );
    assert_eq!(
        fs::read_to_string(root.join("design.md")).unwrap(),
        "original design\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("tasks.md")).unwrap(),
        "original tasks\n"
    );
    assert_ne!(
        &source_document_files(&workspace.path, &fixture.change).unwrap(),
        proposal.source_document_files.as_ref().unwrap(),
    );
    check_recovery(&workspace.path, &fixture.change, &proposal).unwrap();
    let scene = git_scene(&workspace);
    for _ in 0..2 {
        admit_projection(
            &test_git(),
            &workspace.path,
            &fixture.change,
            false,
            std::iter::empty(),
        )
        .unwrap();
        check_recovery(&workspace.path, &fixture.change, &proposal).unwrap();
        super::super::super::definition_documents::write_definition_documents_with_metadata(
            crate::control_plane::process::command_executor().as_ref(),
            &workspace.path,
            fixture._temp.path(),
            None,
            &fixture.change,
            &docs,
            Some(FIXED_METADATA),
        )
        .unwrap();
        assert_eq!(
            source_document_files(&workspace.path, &fixture.change).unwrap(),
            expected
        );
    }
    assert_eq!(git_scene(&workspace), scene);
}

#[test]
fn recovery_rejects_external_overwrites_deletions_and_new_specs() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let original = source_document_files(workspace, &fixture.change).unwrap();
    let proposal = proposal(Some(original), Some(FIXED_METADATA));
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        workspace,
        fixture._temp.path(),
        None,
        &fixture.change,
        &documents(),
        Some(FIXED_METADATA),
    )
    .unwrap();
    for target in ["proposal.md", ".openspec.yaml", "specs/external/spec.md"] {
        let path = root.join(target);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let before = fs::read(&path).ok();
        fs::write(&path, "external edit\n").unwrap();
        let error = check_recovery(workspace, &fixture.change, &proposal).unwrap_err();
        assert!(error.as_error().to_string().contains(target));
        assert_eq!(fs::read_to_string(&path).unwrap(), "external edit\n");
        match before {
            Some(bytes) => fs::write(path, bytes).unwrap(),
            None => fs::remove_file(path).unwrap(),
        }
    }
    fs::remove_file(root.join("tasks.md")).unwrap();
    let error = check_recovery(workspace, &fixture.change, &proposal).unwrap_err();
    assert!(error.as_error().to_string().contains("tasks.md"));
}

#[test]
fn snapshots_reject_symlinks_and_keep_empty_contract_basis_distinct() {
    let fixture = Fixture::new();
    let mut change = fixture.change.clone();
    change.open_spec_change_name = Some("absent".into());
    assert!(
        source_document_files(&fixture.workspace.path, &change)
            .unwrap()
            .is_empty()
    );
    #[cfg(unix)]
    {
        let path = fixture
            .workspace
            .path
            .join("openspec/changes/projection/tasks.md");
        fs::remove_file(&path).unwrap();
        std::os::unix::fs::symlink(fixture.source.join("code.rs"), path).unwrap();
        assert!(source_document_files(&fixture.workspace.path, &fixture.change).is_err());
    }
}

#[test]
fn an_existing_change_readme_is_not_a_writer_target() {
    let fixture = Fixture::new();
    let relative = "openspec/changes/projection/README.md";
    fixture.conflict(relative);
    admit_projection(
        &test_git(),
        &fixture.working().unwrap().path,
        &fixture.change,
        false,
        std::iter::empty(),
    )
    .unwrap();
}

#[test]
fn legacy_approved_projection_without_metadata_preserves_original_files() {
    let fixture = Fixture::new();
    let root = fixture.workspace.path.join("openspec/changes/projection");
    let proposal = proposal(None, None);
    fs::write(root.join("proposal.md"), "historical partial projection").unwrap();
    let error = super::super::super::definition_documents::project_fixed_documents(
        &test_git(),
        &fixture.workspace.path,
        &fixture.change,
        &proposal,
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("validated document metadata")
    );
    assert_eq!(
        fs::read_to_string(root.join("proposal.md")).unwrap(),
        "historical partial projection"
    );
}

#[test]
fn revision_projection_creates_a_new_context_declaration() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let mut proposal = proposal(
        Some(source_document_files(workspace, &fixture.change).unwrap()),
        Some(FIXED_METADATA),
    );
    let declaration = "name: Reviews\nowns: review cycles\nboundary: new declaration\n";
    proposal.documents.as_mut().unwrap().contexts = vec![DefinitionContextDocument {
        context: "reviews".into(),
        content: declaration.into(),
    }];
    proposal.source_context_files = None;
    super::super::super::definition_documents::project_fixed_documents(
        &test_git(),
        workspace,
        &fixture.change,
        &proposal,
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(workspace.join("openspec/specs/reviews/context.yaml")).unwrap(),
        declaration
    );
}

#[test]
fn revision_projection_replaces_an_existing_declaration_and_rejects_drift() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let path = workspace.join("openspec/specs/reviews/context.yaml");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "name: Reviews\nowns: old baseline\nboundary: old\n").unwrap();
    let observed = observe_context_files(workspace).unwrap();
    let mut proposal = proposal(
        Some(source_document_files(workspace, &fixture.change).unwrap()),
        Some(FIXED_METADATA),
    );
    let confirmed = "name: Reviews\nowns: confirmed\nboundary: confirmed\n";
    proposal.documents.as_mut().unwrap().contexts = vec![DefinitionContextDocument {
        context: "reviews".into(),
        content: confirmed.into(),
    }];
    proposal.source_context_files = Some(observed);
    super::super::super::definition_documents::project_fixed_documents(
        &test_git(),
        workspace,
        &fixture.change,
        &proposal,
    )
    .unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), confirmed);

    fs::write(
        &path,
        "name: Reviews\nowns: external drift\nboundary: drift\n",
    )
    .unwrap();
    proposal.documents.as_mut().unwrap().contexts[0].content =
        "name: Reviews\nowns: later confirmed\nboundary: later\n".into();
    let error = super::super::super::definition_documents::project_fixed_documents(
        &test_git(),
        workspace,
        &fixture.change,
        &proposal,
    )
    .unwrap_err();
    assert!(
        error
            .as_error()
            .to_string()
            .contains("openspec/specs/reviews/context.yaml"),
        "{}",
        error.as_error()
    );
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "name: Reviews\nowns: external drift\nboundary: drift\n"
    );
}

#[test]
fn fixed_metadata_is_written_exactly_and_missing_original_basis_is_rejected() {
    let fixture = Fixture::new();
    let root = fixture.workspace.path.join("openspec/changes/projection");
    let metadata =
        "# fixed material\r\nschema: spec-driven\r\ncreated: 2000-01-01\r\nskip_specs: true";
    let proposal = proposal(
        Some(source_document_files(&fixture.workspace.path, &fixture.change).unwrap()),
        Some(metadata),
    );
    check_recovery(&fixture.workspace.path, &fixture.change, &proposal).unwrap();
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        &fixture.workspace.path,
        fixture._temp.path(),
        None,
        &fixture.change,
        proposal.documents.as_ref().unwrap(),
        proposal.projection_metadata.as_deref(),
    )
    .unwrap();
    assert_eq!(
        fs::read(root.join(".openspec.yaml")).unwrap(),
        metadata.as_bytes()
    );
    check_recovery(&fixture.workspace.path, &fixture.change, &proposal).unwrap();
    let mut unbound = proposal.clone();
    unbound.source_document_files = None;
    assert!(check_recovery(&fixture.workspace.path, &fixture.change, &unbound).is_err());
}

#[test]
fn recovery_accepts_confirmed_spec_replacement_after_specs_tree_removal() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let metadata = "schema: spec-driven\ncreated: 2026-10-01\ngoal: Confirmed projection\n";
    let mut proposal = proposal(
        Some(source_document_files(workspace, &fixture.change).unwrap()),
        Some(metadata),
    );
    proposal.documents.as_mut().unwrap().specs.push(sdable_core::authority::DefinitionSpecDocument {
        capability: "new".into(),
        content: "## ADDED Requirements\n\n### Requirement: Confirmed replacement\nSystem SHALL retain the marker.\n\n#### Scenario: Read\n- **WHEN** read\n- **THEN** retain the marker\n".into(),
    });
    check_recovery(workspace, &fixture.change, &proposal).unwrap();
    fs::remove_dir_all(root.join("specs")).unwrap();
    check_recovery(workspace, &fixture.change, &proposal).unwrap();
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        workspace,
        fixture._temp.path(),
        None,
        &fixture.change,
        proposal.documents.as_ref().unwrap(),
        proposal.projection_metadata.as_deref(),
    )
    .unwrap();
    assert!(!root.join("specs/old").exists());
    assert_eq!(
        fs::read_to_string(root.join("specs/new/spec.md")).unwrap(),
        proposal.documents.as_ref().unwrap().specs[0].content
    );
    assert_eq!(
        source_document_files(workspace, &fixture.change).unwrap(),
        expected_document_files(proposal.documents.as_ref().unwrap(), metadata).unwrap()
    );
    check_recovery(workspace, &fixture.change, &proposal).unwrap();
}

#[test]
fn confirmation_accepts_readme_bystanders_but_rejects_changed_write_targets() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let proposal = proposal(
        Some(source_document_files(workspace, &fixture.change).unwrap()),
        Some(FIXED_METADATA),
    );
    fs::write(root.join("README.md"), "independent README edit\n").unwrap();
    fs::write(root.join("notes.md"), "independent notes\n").unwrap();
    check_confirmation(workspace, &fixture.change, &proposal).unwrap();
    for target in ["proposal.md", "specs/old/spec.md", ".openspec.yaml"] {
        let path = root.join(target);
        let original = fs::read(&path).unwrap();
        fs::write(&path, "external target edit\n").unwrap();
        let error = check_confirmation(workspace, &fixture.change, &proposal).unwrap_err();
        assert!(error.as_error().to_string().contains(target));
        assert_eq!(fs::read_to_string(&path).unwrap(), "external target edit\n");
        fs::write(path, original).unwrap();
    }
    check_confirmation(workspace, &fixture.change, &proposal).unwrap();
    assert_eq!(
        fs::read_to_string(root.join("README.md")).unwrap(),
        "independent README edit\n"
    );
}

#[test]
fn absent_target_basis_rejects_a_new_directory_with_or_without_plan_files() {
    let fixture = Fixture::new();
    let mut change = fixture.change.clone();
    change.open_spec_change_name = Some("contract-only".into());
    let workspace = &fixture.workspace.path;
    let original = observe_targets(workspace, &change).unwrap();
    assert!(!original.directory_exists);
    assert!(original.files.is_empty());
    let mut proposal = proposal(Some(original.files), Some(FIXED_METADATA));
    proposal.source_directory_exists = Some(original.directory_exists);
    check_confirmation(workspace, &change, &proposal).unwrap();
    let root = workspace.join("openspec/changes/contract-only");
    fs::create_dir_all(&root).unwrap();
    for file in [None, Some("README.md"), Some("proposal.md")] {
        if let Some(file) = file {
            fs::write(root.join(file), "external material\n").unwrap();
        }
        let error = check_confirmation(workspace, &change, &proposal).unwrap_err();
        assert!(error.is_rejection());
        assert!(error.as_error().to_string().contains("directory changed"));
        let outcome =
            crate::agents::tool_handler(move |_| Err::<serde_json::Value, _>(error.clone()))(
                serde_json::json!({}),
            )
            .unwrap();
        assert!(outcome.is_error);
        assert_eq!(outcome.data.unwrap()["issues"][0]["path"], "definition");
        if let Some(file) = file {
            assert_eq!(
                fs::read_to_string(root.join(file)).unwrap(),
                "external material\n"
            );
        }
    }
}

#[test]
fn observed_existing_empty_directory_retains_bystanders_but_rejects_removal() {
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let mut change = fixture.change.clone();
    change.open_spec_change_name = Some("empty-existing".into());
    let root = workspace.join("openspec/changes/empty-existing");
    fs::create_dir_all(&root).unwrap();
    let original = observe_targets(workspace, &change).unwrap();
    assert!(original.directory_exists);
    assert!(original.files.is_empty());
    let mut proposal = proposal(Some(original.files), Some(FIXED_METADATA));
    proposal.source_directory_exists = Some(original.directory_exists);
    check_confirmation(workspace, &change, &proposal).unwrap();
    fs::write(root.join("README.md"), "independent material\n").unwrap();
    check_confirmation(workspace, &change, &proposal).unwrap();
    fs::remove_dir_all(root).unwrap();
    assert!(check_confirmation(workspace, &change, &proposal).is_err());
}

#[test]
fn historical_empty_basis_does_not_invent_directory_observation() {
    let fixture = Fixture::new();
    let mut change = fixture.change.clone();
    change.open_spec_change_name = Some("historical-unknown".into());
    let workspace = &fixture.workspace.path;
    let proposal = proposal(Some(BTreeMap::new()), Some(FIXED_METADATA));
    for exists in [false, true] {
        if exists {
            fs::create_dir_all(workspace.join("openspec/changes/historical-unknown")).unwrap();
        }
        let error = check_confirmation(workspace, &change, &proposal).unwrap_err();
        assert!(error.is_rejection());
        assert!(
            error
                .as_error()
                .to_string()
                .contains("prepare and submit again")
        );
    }
}

#[test]
fn first_projection_retries_after_real_metadata_or_proposal_write_without_runtime_regeneration() {
    struct FailAfter<'a>(&'a str);
    impl super::super::super::definition_materials::DefinitionSteps for FailAfter<'_> {
        fn run<T>(
            &self,
            key: &str,
            work: impl FnOnce() -> Result<T, ErrorInput>,
        ) -> Result<T, ErrorInput> {
            let result = work()?;
            if key == self.0 {
                return Err("interrupted after actual projection write".into());
            }
            Ok(result)
        }
    }
    for interrupted in ["createChange", "writeProposal"] {
        let fixture = Fixture::new();
        let workspace = &fixture.workspace.path;
        let mut change = fixture.change.clone();
        change.open_spec_change_name = Some("contract-only".into());
        let root = workspace.join("openspec/changes/contract-only");
        assert!(!root.exists());
        let mut proposal = proposal(
            Some(source_document_files(workspace, &change).unwrap()),
            Some(FIXED_METADATA),
        );
        proposal.source_directory_exists = Some(false);
        check_confirmation(workspace, &change, &proposal).unwrap();
        let failure = super::super::super::definition_documents::write_definition_documents_with_metadata_and_steps(crate::control_plane::process::command_executor().as_ref(),
            workspace, fixture._temp.path(), None, &change, proposal.documents.as_ref().unwrap(),
            proposal.projection_metadata.as_deref(), &FailAfter(interrupted),
        ).unwrap_err();
        assert!(
            failure
                .as_error()
                .to_string()
                .contains("interrupted after actual projection write")
        );
        assert_eq!(
            fs::read_to_string(root.join(".openspec.yaml")).unwrap(),
            FIXED_METADATA
        );
        assert_eq!(
            root.join("proposal.md").exists(),
            interrupted == "writeProposal"
        );
        assert!(!root.join("design.md").exists());
        fs::write(
            root.join("README.md"),
            "bystander added during interruption\n",
        )
        .unwrap();
        let reloaded: sdable_core::authority::definition_revision::DefinitionRevisionProposal =
            serde_json::from_slice(&serde_json::to_vec(&proposal).unwrap()).unwrap();
        assert_eq!(reloaded.source_directory_exists, Some(false));
        assert!(check_confirmation(workspace, &change, &reloaded).is_err());
        admit_projection(&test_git(), workspace, &change, false, std::iter::empty()).unwrap();
        check_recovery(workspace, &change, &reloaded).unwrap();
        super::super::super::definition_documents::write_definition_documents_with_metadata(
            crate::control_plane::process::command_executor().as_ref(),
            workspace,
            fixture._temp.path(),
            None,
            &change,
            reloaded.documents.as_ref().unwrap(),
            reloaded.projection_metadata.as_deref(),
        )
        .unwrap();
        assert_eq!(
            source_document_files(workspace, &change).unwrap(),
            expected_document_files(reloaded.documents.as_ref().unwrap(), FIXED_METADATA).unwrap()
        );
        assert_eq!(
            fs::read_to_string(root.join("README.md")).unwrap(),
            "bystander added during interruption\n"
        );
        check_recovery(workspace, &change, &reloaded).unwrap();
    }
}

#[test]
fn external_files_are_written_by_path_and_retried_without_duplicating_effects() {
    fn external(review: &str, notes: Option<&str>, keep_spec: bool) -> DefinitionDocuments {
        let mut files = vec![sdable_core::authority::DefinitionFileDocument {
            path: "review.md".into(),
            content: review.into(),
        }];
        if let Some(notes) = notes {
            files.push(sdable_core::authority::DefinitionFileDocument {
                path: "notes.md".into(),
                content: notes.into(),
            });
        }
        if keep_spec {
            files.push(sdable_core::authority::DefinitionFileDocument {
                path: "specs/admission/spec.md".into(),
                content: "## ADDED Requirements\n\n### Requirement: Custom file\n".into(),
            });
        }
        DefinitionDocuments {
            references: Vec::new(),
            files,
            contexts: Vec::new(),
            proposal: String::new(),
            design: String::new(),
            tasks: String::new(),
            specs: Vec::new(),
        }
    }
    let metadata = "schema: project-workflow\ncreated: 2026-10-01\ngoal: External projection\n";
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let first = external("review one\n", None, true);
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        workspace,
        fixture._temp.path(),
        None,
        &fixture.change,
        &first,
        Some(metadata),
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("review.md")).unwrap(),
        "review one\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("specs/admission/spec.md")).unwrap(),
        "## ADDED Requirements\n\n### Requirement: Custom file\n"
    );
    for removed in ["proposal.md", "design.md", "tasks.md", "specs/old/spec.md"] {
        assert!(!root.join(removed).exists(), "{removed}");
    }

    let scene = fs::read(root.join("review.md")).unwrap();
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        workspace,
        fixture._temp.path(),
        None,
        &fixture.change,
        &first,
        Some(metadata),
    )
    .unwrap();
    assert_eq!(fs::read(root.join("review.md")).unwrap(), scene);

    let second = external("review two\n", Some("new notes\n"), false);
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        workspace,
        fixture._temp.path(),
        None,
        &fixture.change,
        &second,
        Some(metadata),
    )
    .unwrap();
    assert_eq!(
        fs::read_to_string(root.join("review.md")).unwrap(),
        "review two\n"
    );
    assert_eq!(
        fs::read_to_string(root.join("notes.md")).unwrap(),
        "new notes\n"
    );
    assert!(!root.join("specs/admission/spec.md").exists());
}

#[test]
fn external_file_deletion_retries_after_interruption_without_recreating_the_file() {
    fn external(review: &str, note: Option<&str>) -> DefinitionDocuments {
        let mut files = vec![sdable_core::authority::DefinitionFileDocument {
            path: "review.md".into(),
            content: review.into(),
        }];
        if let Some(note) = note {
            files.push(sdable_core::authority::DefinitionFileDocument {
                path: "notes/a.md".into(),
                content: note.into(),
            });
        }
        DefinitionDocuments {
            references: Vec::new(),
            files,
            contexts: Vec::new(),
            proposal: String::new(),
            design: String::new(),
            tasks: String::new(),
            specs: Vec::new(),
        }
    }
    let metadata = "schema: project-workflow\ncreated: 2026-10-01\ngoal: External projection\n";
    let fixture = Fixture::new();
    let workspace = &fixture.workspace.path;
    let root = workspace.join("openspec/changes/projection");
    let mut change = fixture.change.clone();
    let first = external("review one\n", Some("note one\n"));
    change.definition_documents = Some(first.clone());
    super::super::super::definition_documents::write_definition_documents_with_metadata(
        crate::control_plane::process::command_executor().as_ref(),
        workspace,
        fixture._temp.path(),
        None,
        &change,
        &first,
        Some(metadata),
    )
    .unwrap();
    assert!(root.join("notes/a.md").is_file());
    let original = source_document_files(workspace, &change).unwrap();
    let second = external("review two\n", None);
    let proposal: sdable_core::authority::definition_revision::DefinitionRevisionProposal =
        serde_json::from_value(serde_json::json!({
            "sourceDocumentsFingerprint": "observed-before-approval",
            "sourceDocumentFiles": original,
            "projectionMetadata": metadata,
            "description": "Confirmed projection",
            "documents": second,
            "specImpacts": [],
            "requirements": [],
        }))
        .unwrap();

    fs::remove_file(root.join("notes/a.md")).unwrap();
    super::super::super::definition_documents::project_fixed_documents(
        &test_git(),
        workspace,
        &change,
        &proposal,
    )
    .unwrap();
    assert!(!root.join("notes/a.md").exists());
    assert_eq!(
        fs::read_to_string(root.join("review.md")).unwrap(),
        "review two\n"
    );

    super::super::super::definition_documents::project_fixed_documents(
        &test_git(),
        workspace,
        &change,
        &proposal,
    )
    .unwrap();
    assert!(!root.join("notes/a.md").exists());
    assert_eq!(
        fs::read_to_string(root.join("review.md")).unwrap(),
        "review two\n"
    );
}

#[test]
fn the_projection_workspace_owns_the_change_fixed_schema() {
    let fixture = Fixture::new();
    let workspace =
        crate::commands::workspace_resolution::verified_definition_projection_workspace(
            &test_git(),
            &fixture.source,
            &fixture.change,
        )
        .unwrap();
    fs::remove_dir_all(fixture.source.join("openspec/changes/projection")).unwrap();
    assert!(
        sdable_core::openspec::read_change_schema(&fixture.source, "projection").is_err(),
        "the Project main checkout no longer owns the Change"
    );
    assert_eq!(
        sdable_core::openspec::read_change_schema(&workspace.path, "projection").unwrap(),
        "spec-driven"
    );
}
